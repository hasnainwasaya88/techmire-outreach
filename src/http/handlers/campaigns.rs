use std::collections::BTreeMap;

use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::{ToSpan, civil};
use laravel::validation::{ValidRequest, invalid};
use serde_json::{Value, json};

use crate::actions::audit::{self, Entry};
use crate::actions::{campaigns, sending};
use crate::models::{
    Campaign, CampaignPolicy, CampaignStatus, Contact, ContactList, Direction, Enrollment, EnrollmentStatus, Mailbox,
    Membership, Message, MessageStatus, Organization, OrganizationSettingsPolicy, Template, User,
};
use crate::support::sending_window::parse_time;
use crate::support::{template, tenancy};

#[laravel::input]
#[validate(authorize(CampaignPolicy::create))]
pub struct NewCampaign {
    #[validate(required, max_length(255))]
    name: String,
    owner_id: Option<u64>,
}

#[laravel::input]
#[validate(authorize(CampaignPolicy::update, route("campaign")))]
pub struct EditCampaign {
    #[validate(required, max_length(255))]
    name: String,
    #[validate(max_length(2000))]
    description: Option<String>,
    owner_id: Option<u64>,
    #[validate(max_items(50))]
    list_ids: Vec<u64>,
    #[validate(max_items(20))]
    mailbox_ids: Vec<u64>,
    #[validate(required, max_length(64))]
    timezone: String,
    #[validate(max_items(7))]
    working_days: Vec<i8>,
    #[validate(required, max_length(5))]
    window_start: String,
    #[validate(required, max_length(5))]
    window_end: String,
    #[validate(max_length(10))]
    starts_on: Option<String>,
    #[validate(max_length(10))]
    ends_on: Option<String>,
    #[validate(required, min_value(1), max_value(5000))]
    daily_limit: i32,
    stop_on_reply: bool,
}

/// The organization's people, for picking a campaign's owner.
async fn members(organization_id: u64) -> laravel::Result<Vec<Value>> {
    let ids = Membership::query()
        .filter(Membership::organization_id.eq(organization_id))
        .pluck(Membership::user_id)
        .await?;
    Ok(User::query()
        .filter(User::id.is_in(ids))
        .order_by(User::name.asc())
        .get()
        .await?
        .iter()
        .map(|user| json!({ "id": user.id, "name": user.name, "email": user.email }))
        .collect())
}

async fn check_owner(organization_id: u64, owner_id: Option<u64>) -> laravel::Result<()> {
    if let Some(owner_id) = owner_id {
        let member = Membership::query()
            .filter(Membership::organization_id.eq(organization_id) & Membership::user_id.eq(owner_id))
            .exists()
            .await?;
        if !member {
            invalid!(owner_id => "Pick someone in your organisation.");
        }
    }
    Ok(())
}

fn parse_date(text: &Option<String>) -> Result<Option<civil::Date>, ()> {
    match text.as_deref().map(str::trim).filter(|text| !text.is_empty()) {
        None => Ok(None),
        Some(text) => text.parse::<civil::Date>().map(Some).map_err(|_| ()),
    }
}

async fn count_messages(campaign_id: u64, status: MessageStatus) -> laravel::Result<u64> {
    Message::query()
        .filter(
            Message::campaign_id.eq(campaign_id)
                & Message::direction.eq(Direction::Outbound)
                & Message::status.eq(status),
        )
        .count()
        .await
}

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let organization_id = tenancy::organization_id(&user)?;
    let organization = Organization::find_or_fail(organization_id).await?;

    let people: BTreeMap<u64, String> = members(organization_id)
        .await?
        .iter()
        .filter_map(|member| Some((member["id"].as_u64()?, member["name"].as_str()?.to_owned())))
        .collect();

    let mut rows = Vec::new();
    for campaign in Campaign::query()
        .filter(Campaign::in_organization(organization_id))
        .order_by(Campaign::id.desc())
        .get()
        .await?
    {
        let enrolled = Enrollment::query()
            .filter(Enrollment::campaign_id.eq(campaign.id))
            .count()
            .await?;
        let replied = Enrollment::query()
            .filter(Enrollment::campaign_id.eq(campaign.id) & Enrollment::status.eq(EnrollmentStatus::Replied))
            .count()
            .await?;
        let sent = count_messages(campaign.id, MessageStatus::Sent).await?;
        let mut row = json!(campaign);
        row["owner_name"] = json!(campaign.owner_id.and_then(|id| people.get(&id)));
        row["enrolled"] = json!(enrolled);
        row["sent"] = json!(sent);
        row["replied"] = json!(replied);
        rows.push(row);
    }

    Ok(inertia::render(
        "Campaigns/Index",
        props! {
            "campaigns" => rows,
            "members" => members(organization_id).await?,
            "canCreate" => user.can(CampaignPolicy::create, ()).await?,
            "canStopAll" => user.can(OrganizationSettingsPolicy::update, ()).await?,
            "sendingPausedAt" => organization.sending_paused_at,
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    form: ValidRequest<NewCampaign>,
) -> laravel::Result<Redirect> {
    let organization_id = tenancy::organization_id(&user)?;
    check_owner(organization_id, form.owner_id).await?;

    let campaign = create!(Campaign {
        organization_id,
        created_by: Some(user.id),
        owner_id: Some(form.owner_id.unwrap_or(user.id)),
        name: form.name.trim(),
        status: CampaignStatus::Draft,
        timezone: "Europe/London",
        working_days: "1,2,3,4,5",
        window_start: "09:00",
        window_end: "16:00",
        daily_limit: 100,
        stop_on_reply: true,
    })
    .await?;

    audit::record(
        form.request(),
        Entry::new("campaign.created", &user)
            .on("campaign", campaign.id)
            .changes(json!({ "name": campaign.name })),
    )
    .await?;

    Ok(redirect!(show, campaign.id).with(
        "status",
        "Campaign created. Add lists, mailboxes and emails, then review it.",
    ))
}

pub async fn show(Authenticated(user): Authenticated<User>, campaign: Campaign) -> laravel::Result<Page> {
    user.authorize(CampaignPolicy::view, &campaign).await?;
    let organization_id = campaign.organization_id;
    let organization = Organization::find_or_fail(organization_id).await?;

    let steps = campaigns::steps(&campaign).await?;
    let mailboxes = campaigns::mailboxes(&campaign).await?;
    let lists = campaign.lists().get().await?;

    let mut all_lists = Vec::new();
    for list in ContactList::query()
        .filter(ContactList::in_organization(organization_id))
        .order_by(ContactList::name.asc())
        .get()
        .await?
    {
        let count = list.contacts().count().await?;
        all_lists.push(json!({ "id": list.id, "name": list.name, "contacts_count": count }));
    }
    let all_mailboxes: Vec<Value> = Mailbox::query()
        .filter(Mailbox::in_organization(organization_id))
        .order_by(Mailbox::email.asc())
        .get()
        .await?
        .iter()
        .map(|mailbox| {
            json!({ "id": mailbox.id, "email": mailbox.email, "eligible": mailbox.is_eligible(),
                    "daily_limit": mailbox.daily_limit, "status": mailbox.status })
        })
        .collect();

    // A sample contact for the preview: the first one enrolled, or the first in the lists.
    let audience = campaigns::audience(&campaign).await?;
    let sample_id = match Enrollment::query()
        .filter(Enrollment::campaign_id.eq(campaign.id))
        .first()
        .await?
    {
        Some(enrollment) => Some(enrollment.contact_id),
        None => audience.ready.first().copied(),
    };
    let sample = match sample_id {
        Some(id) => Contact::find(id).await?,
        None => None,
    };
    let known: Vec<String> = sample
        .as_ref()
        .and_then(|contact| contact.custom_fields.as_ref())
        .and_then(Value::as_object)
        .map(|fields| {
            fields
                .keys()
                .map(|key| key.trim().to_lowercase().replace(' ', "_"))
                .collect()
        })
        .unwrap_or_default();

    let preview_mailbox = mailboxes.first().cloned();
    let steps: Vec<Value> = steps
        .iter()
        .map(|step| {
            let mut value = json!(step);
            value["warnings"] = json!(template::warnings(
                if step.reply_in_thread && step.position > 1 {
                    "Re: thread"
                } else {
                    &step.subject
                },
                &step.body,
                &known
            ));
            if let (Some(contact), Some(mailbox)) = (&sample, &preview_mailbox) {
                let values = sending::values_for(contact, mailbox, &organization);
                let subject = template::render(&step.subject, &values);
                let body = template::render(&step.body, &values);
                let footer = sending::footer(&organization, mailbox, "https://…/u/…");
                let mut missing = subject.missing;
                missing.extend(body.missing);
                value["preview"] = json!({
                    "to": contact.email,
                    "from": mailbox.email,
                    "subject": subject.text,
                    "body": format!("{}{}", body.text.trim_end(), footer),
                    "missing": missing,
                });
            }
            value
        })
        .collect();

    let mut by_enrollment = BTreeMap::new();
    for status in [
        EnrollmentStatus::Active,
        EnrollmentStatus::Paused,
        EnrollmentStatus::Completed,
        EnrollmentStatus::Replied,
        EnrollmentStatus::Unsubscribed,
        EnrollmentStatus::Bounced,
        EnrollmentStatus::Removed,
        EnrollmentStatus::Stopped,
    ] {
        let count = Enrollment::query()
            .filter(Enrollment::campaign_id.eq(campaign.id) & Enrollment::status.eq(status))
            .count()
            .await?;
        by_enrollment.insert(json!(status).as_str().unwrap_or_default().to_owned(), count);
    }
    let mut by_message = BTreeMap::new();
    for status in [
        MessageStatus::Scheduled,
        MessageStatus::Held,
        MessageStatus::Queued,
        MessageStatus::Sending,
        MessageStatus::Sent,
        MessageStatus::Retrying,
        MessageStatus::Failed,
        MessageStatus::Bounced,
        MessageStatus::Cancelled,
    ] {
        by_message.insert(
            json!(status).as_str().unwrap_or_default().to_owned(),
            count_messages(campaign.id, status).await?,
        );
    }

    // Emails sent per day over the last fortnight, in the campaign's timezone.
    let since = laravel::now().timestamp() - (14 * 24).hours();
    let mut per_day: BTreeMap<String, u64> = BTreeMap::new();
    for sent_at in Message::query()
        .filter(Message::campaign_id.eq(campaign.id) & Message::sent_at.ge(since))
        .pluck(Message::sent_at)
        .await?
        .into_iter()
        .flatten()
    {
        if let Ok(zoned) = sent_at.in_tz(&campaign.timezone) {
            *per_day.entry(zoned.date().to_string()).or_default() += 1;
        }
    }

    let problems: Vec<Value> = Message::query()
        .filter(
            Message::campaign_id.eq(campaign.id)
                & Message::status.is_in([
                    MessageStatus::Held,
                    MessageStatus::Failed,
                    MessageStatus::Bounced,
                    MessageStatus::Retrying,
                ]),
        )
        .order_by(Message::updated_at.desc())
        .limit(100)
        .get()
        .await?
        .iter()
        .map(|message| {
            json!({ "id": message.id, "to": message.to_email, "step": message.step, "status": message.status,
                    "reason": message.held_reason.clone().or(message.last_error.clone()),
                    "attempts": message.attempts, "next_attempt_at": message.next_attempt_at,
                    "updated_at": message.updated_at })
        })
        .collect();

    let recent: Vec<Value> = Message::query()
        .filter(Message::campaign_id.eq(campaign.id) & Message::direction.eq(Direction::Outbound))
        .filter(Message::status.is_in([MessageStatus::Sent, MessageStatus::Scheduled, MessageStatus::Sending]))
        .order_by(Message::id.desc())
        .limit(50)
        .get()
        .await?
        .iter()
        .map(|message| {
            json!({ "id": message.id, "to": message.to_email, "step": message.step, "status": message.status,
                    "subject": message.subject, "due_at": message.due_at, "sent_at": message.sent_at })
        })
        .collect();

    let enrollments = Enrollment::query()
        .filter(Enrollment::campaign_id.eq(campaign.id))
        .order_by(Enrollment::id.asc())
        .limit(200)
        .get()
        .await?;
    let contact_ids: Vec<u64> = enrollments.iter().map(|enrollment| enrollment.contact_id).collect();
    let emails: BTreeMap<u64, String> = Contact::query()
        .filter(Contact::id.is_in(contact_ids))
        .get()
        .await?
        .into_iter()
        .map(|contact| (contact.id, contact.email))
        .collect();
    let enrollments: Vec<Value> = enrollments
        .iter()
        .map(|enrollment| {
            let mut value = json!(enrollment);
            value["email"] = json!(emails.get(&enrollment.contact_id));
            value
        })
        .collect();

    let templates = Template::query()
        .filter(Template::organization_id.eq(organization_id))
        .order_by(Template::name.asc())
        .get()
        .await?;

    let reviewer = match campaign.reviewed_by {
        Some(id) => User::find(id).await?.map(|user| user.name),
        None => None,
    };
    let checklist = campaigns::checklist(&campaign).await?;

    Ok(inertia::render(
        "Campaigns/Show",
        props! {
            "campaign" => &campaign,
            "listIds" => lists.iter().map(|list| list.id).collect::<Vec<_>>(),
            "mailboxIds" => mailboxes.iter().map(|mailbox| mailbox.id).collect::<Vec<_>>(),
            "lists" => all_lists,
            "mailboxes" => all_mailboxes,
            "members" => members(organization_id).await?,
            "steps" => steps,
            "variables" => template::STANDARD,
            "templates" => templates,
            "checklist" => checklist,
            "audience" => json!({ "ready": audience.ready.len(), "in_lists": audience.in_lists,
                                   "suppressed_or_invalid": audience.suppressed_or_invalid,
                                   "in_other_campaign": audience.in_other_campaign,
                                   "not_verified_valid": audience.not_verified_valid }),
            "reviewer" => reviewer,
            "report" => json!({ "enrollments": by_enrollment, "messages": by_message, "per_day": per_day }),
            "problems" => problems,
            "recent" => recent,
            "enrollments" => enrollments,
            "can" => json!({
                "update": user.can(CampaignPolicy::update, &campaign).await?,
                "launch": user.can(CampaignPolicy::launch, &campaign).await?,
                "review": user.can(CampaignPolicy::review, &campaign).await?,
                "delete": user.can(CampaignPolicy::delete, &campaign).await?,
                "auto_launch": user.can(OrganizationSettingsPolicy::update, ()).await?,
                "include_risky": user.can(OrganizationSettingsPolicy::update, ()).await?,
            }),
        },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut campaign: Campaign,
    form: ValidRequest<EditCampaign>,
) -> laravel::Result<Redirect> {
    let organization_id = campaign.organization_id;
    if !campaign.is_editable() {
        invalid!(name => "Pause the campaign before changing its settings.");
    }
    check_owner(organization_id, form.owner_id).await?;
    if laravel::now().timestamp().in_tz(form.timezone.trim()).is_err() {
        invalid!(timezone => "Unknown timezone.");
    }
    let (Some(start), Some(end)) = (parse_time(&form.window_start), parse_time(&form.window_end)) else {
        invalid!(window_start => "Use times like 09:00 and 16:00.");
    };
    if start >= end {
        invalid!(window_end => "The window must end after it starts.");
    }
    let Ok(starts_on) = parse_date(&form.starts_on) else {
        invalid!(starts_on => "Use a date like 2027-01-11.");
    };
    let Ok(ends_on) = parse_date(&form.ends_on) else {
        invalid!(ends_on => "Use a date like 2027-01-11.");
    };
    if let (Some(starts), Some(ends)) = (starts_on, ends_on)
        && ends < starts
    {
        invalid!(ends_on => "The end date is before the start date.");
    }

    let mut days: Vec<i8> = form
        .working_days
        .iter()
        .copied()
        .filter(|day| (1..=7).contains(day))
        .collect();
    days.sort_unstable();
    days.dedup();

    let list_ids: Vec<u64> = ContactList::query()
        .filter(ContactList::in_organization(organization_id) & ContactList::id.is_in(form.list_ids.clone()))
        .pluck(ContactList::id)
        .await?;
    let mailbox_ids: Vec<u64> = Mailbox::query()
        .filter(Mailbox::in_organization(organization_id) & Mailbox::id.is_in(form.mailbox_ids.clone()))
        .pluck(Mailbox::id)
        .await?;

    let owner_changed = form.owner_id != campaign.owner_id;
    update!(campaign {
        name: form.name.trim(),
        description: form.description.clone().filter(|text| !text.trim().is_empty()),
        owner_id: form.owner_id,
        timezone: form.timezone.trim(),
        working_days: days.iter().map(i8::to_string).collect::<Vec<_>>().join(","),
        window_start: format!("{:02}:{:02}", start.hour(), start.minute()),
        window_end: format!("{:02}:{:02}", end.hour(), end.minute()),
        starts_on,
        ends_on,
        daily_limit: form.daily_limit,
        stop_on_reply: form.stop_on_reply,
    })
    .await?;
    campaign.lists().sync(&list_ids).await?;
    campaign.mailboxes().sync(&mailbox_ids).await?;
    if owner_changed {
        campaigns::clear_review(&mut campaign).await?;
    }

    audit::record(
        form.request(),
        Entry::new("campaign.updated", &user)
            .on("campaign", campaign.id)
            .changes(json!({ "lists": list_ids, "mailboxes": mailbox_ids, "daily_limit": form.daily_limit })),
    )
    .await?;

    Ok(Redirect::back().with("status", "Campaign settings saved."))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    campaign: Campaign,
    request: Request,
) -> laravel::Result<Redirect> {
    user.authorize(CampaignPolicy::delete, &campaign).await?;
    if campaign.status != CampaignStatus::Draft {
        return Ok(Redirect::back().with("status", "Only draft campaigns can be deleted. Stop it instead."));
    }

    let (id, name) = (campaign.id, campaign.name.clone());
    campaign.delete().await?;
    audit::record(
        &request,
        Entry::new("campaign.deleted", &user)
            .on("campaign", id)
            .changes(json!({ "name": name })),
    )
    .await?;

    Ok(redirect!(index).with("status", "Campaign deleted."))
}

//! A campaign's audience, its pre-launch checklist, and moving it between draft, active,
//! paused and stopped.

use std::collections::HashSet;

use laravel::db::{self, col, values};
use laravel::model::update;
use serde::Serialize;

use crate::actions::enrollments;
use crate::actions::suppression::SuppressedSet;
use crate::models::{
    Campaign, CampaignStatus, Contact, Enrollment, EnrollmentStatus, Mailbox, Organization, SequenceStep,
};
use crate::support::sending_window::Window;

#[derive(Debug, Clone, Serialize)]
pub struct Check {
    pub label: &'static str,
    pub ok: bool,
    pub detail: Option<String>,
}

impl Check {
    fn new(label: &'static str, ok: bool, detail: impl Into<Option<String>>) -> Self {
        Self {
            label,
            ok,
            detail: if ok { None } else { detail.into() },
        }
    }
}

pub fn window(campaign: &Campaign) -> Window {
    Window::new(
        &campaign.timezone,
        campaign.days(),
        &campaign.window_start,
        &campaign.window_end,
    )
}

pub async fn steps(campaign: &Campaign) -> laravel::Result<Vec<SequenceStep>> {
    SequenceStep::query()
        .filter(SequenceStep::campaign_id.eq(campaign.id))
        .order_by(SequenceStep::position.asc())
        .get()
        .await
}

pub async fn mailboxes(campaign: &Campaign) -> laravel::Result<Vec<Mailbox>> {
    campaign.mailboxes().get().await
}

#[derive(Debug, Default, Serialize)]
pub struct Audience {
    /// Contacts that will be enrolled at launch.
    pub ready: Vec<u64>,
    pub in_lists: usize,
    pub suppressed_or_invalid: usize,
    /// Already in another active campaign: one campaign at a time per contact.
    pub in_other_campaign: usize,
}

/// Who launching (or re-checking) the campaign would enroll from its lists.
pub async fn audience(campaign: &Campaign) -> laravel::Result<Audience> {
    let list_ids: Vec<u64> = campaign.lists().get().await?.iter().map(|list| list.id).collect();
    if list_ids.is_empty() {
        return Ok(Audience::default());
    }

    let member_ids: Vec<u64> = db::table("contact_contact_list")
        .filter(col("contact_list_id").is_in(list_ids))
        .distinct()
        .pluck("contact_id")
        .await?;

    let mut audience = Audience {
        in_lists: member_ids.len(),
        ..Audience::default()
    };

    let suppressed = SuppressedSet::load(campaign.organization_id).await?;
    let enrolled_here: HashSet<u64> = Enrollment::query()
        .filter(Enrollment::campaign_id.eq(campaign.id))
        .pluck(Enrollment::contact_id)
        .await?
        .into_iter()
        .collect();

    for chunk in member_ids.chunks(1_000) {
        let contacts = Contact::query()
            .filter(Contact::in_organization(campaign.organization_id) & Contact::id.is_in(chunk.to_vec()))
            .get()
            .await?;
        let busy: HashSet<u64> = Enrollment::query()
            .filter(
                Enrollment::contact_id.is_in(chunk.to_vec())
                    & Enrollment::campaign_id.ne(campaign.id)
                    & Enrollment::status.is_in(EnrollmentStatus::OPEN),
            )
            .pluck(Enrollment::contact_id)
            .await?
            .into_iter()
            .collect();

        for contact in contacts {
            if enrolled_here.contains(&contact.id) {
                continue;
            }
            let sendable = contact.status == crate::models::ContactStatus::Active
                && contact.verification_status != crate::models::VerificationStatus::Invalid
                && !suppressed.contains(&contact.email);
            if !sendable {
                audience.suppressed_or_invalid += 1;
            } else if busy.contains(&contact.id) {
                audience.in_other_campaign += 1;
            } else {
                audience.ready.push(contact.id);
            }
        }
    }

    Ok(audience)
}

/// Everything that must be true before launch. Launch is refused while any check fails.
pub async fn checklist(campaign: &Campaign) -> laravel::Result<Vec<Check>> {
    let steps = steps(campaign).await?;
    let mailboxes = mailboxes(campaign).await?;
    let organization = Organization::find_or_fail(campaign.organization_id).await?;
    let enrolled = Enrollment::query()
        .filter(Enrollment::campaign_id.eq(campaign.id))
        .count()
        .await?;
    let ready = audience(campaign).await?.ready.len() as u64;
    let window = window(campaign);

    let empty_step = steps
        .iter()
        .find(|step| step.subject.trim().is_empty() && !step.reply_in_thread || step.body.trim().is_empty());

    Ok(vec![
        Check::new(
            "The sequence has at least one email",
            !steps.is_empty(),
            "Add a step.".to_owned(),
        ),
        Check::new(
            "Every email has a subject and a body",
            !steps.is_empty() && empty_step.is_none(),
            empty_step.map(|step| format!("Step {} is missing its subject or body.", step.position)),
        ),
        Check::new(
            "At least one connected mailbox sends it",
            mailboxes.iter().any(Mailbox::is_eligible),
            "Pick a mailbox that is connected and active.".to_owned(),
        ),
        Check::new(
            "It has contacts to email",
            ready + enrolled > 0,
            "Add a list with valid, unsuppressed contacts.".to_owned(),
        ),
        Check::new(
            "Working days and hours are set",
            !window.days.is_empty() && window.start < window.end,
            "Pick at least one day, and a start time before the end time.".to_owned(),
        ),
        Check::new(
            "The organisation's postal address is set (for the footer)",
            organization
                .postal_address
                .as_deref()
                .is_some_and(|address| !address.trim().is_empty()),
            "Add it under Settings.".to_owned(),
        ),
        Check::new(
            "Sending isn't stopped for the organisation",
            organization.sending_paused_at.is_none(),
            "An admin used Emergency stop.".to_owned(),
        ),
        Check::new(
            "The owner has reviewed it",
            campaign.reviewed_at.is_some(),
            "The campaign's owner marks it reviewed after checking every email.".to_owned(),
        ),
    ])
}

/// Enrolls the ready audience. Called at launch, and again on resume to pick up list additions.
pub async fn enroll(campaign: &Campaign) -> laravel::Result<usize> {
    let ready = audience(campaign).await?.ready;
    let now = laravel::now().timestamp();
    let first = match campaign.starts_on {
        Some(date) => date
            .to_datetime(laravel::time::civil::Time::midnight())
            .in_tz(&campaign.timezone)
            .map(|start| start.timestamp().max(now))
            .unwrap_or(now),
        None => now,
    };
    let first = window(campaign).next_open(first);

    for chunk in ready.chunks(500) {
        let rows: Vec<_> = chunk
            .iter()
            .map(|contact_id| {
                values! {
                    organization_id: campaign.organization_id,
                    campaign_id: campaign.id,
                    contact_id: *contact_id,
                    status: EnrollmentStatus::Active,
                    current_step: 0,
                    next_send_at: first,
                    created_at: now,
                    updated_at: now,
                }
            })
            .collect();
        db::table("enrollments").insert_or_ignore(rows).await?;
    }

    Ok(ready.len())
}

pub async fn launch(campaign: &mut Campaign) -> laravel::Result<usize> {
    let enrolled = enroll(campaign).await?;
    update!(campaign {
        status: CampaignStatus::Active,
        launched_at: Some(laravel::now().timestamp()),
        paused_at: None,
        paused_reason: None,
    })
    .await?;
    Ok(enrolled)
}

pub async fn pause(campaign: &mut Campaign, reason: &str) -> laravel::Result<()> {
    update!(campaign {
        status: CampaignStatus::Paused,
        paused_at: Some(laravel::now().timestamp()),
        paused_reason: Some(reason.to_owned()),
    })
    .await
}

pub async fn resume(campaign: &mut Campaign) -> laravel::Result<usize> {
    let enrolled = enroll(campaign).await?;
    update!(campaign {
        status: CampaignStatus::Active,
        paused_at: None,
        paused_reason: None,
    })
    .await?;
    Ok(enrolled)
}

/// Ends the campaign for good: every open enrollment stops and unsent mail is cancelled.
pub async fn stop(campaign: &mut Campaign) -> laravel::Result<()> {
    update!(campaign {
        status: CampaignStatus::Stopped,
        stopped_at: Some(laravel::now().timestamp()),
    })
    .await?;

    let open = Enrollment::query()
        .filter(Enrollment::campaign_id.eq(campaign.id) & Enrollment::status.is_in(EnrollmentStatus::OPEN))
        .get()
        .await?;
    for mut enrollment in open {
        enrollments::end(&mut enrollment, EnrollmentStatus::Stopped, "The campaign was stopped.").await?;
    }
    Ok(())
}

/// Editing the emails after the owner's check means they must check again.
pub async fn clear_review(campaign: &mut Campaign) -> laravel::Result<()> {
    if campaign.reviewed_at.is_some() {
        update!(campaign {
            reviewed_at: None,
            reviewed_by: None
        })
        .await?;
    }
    Ok(())
}

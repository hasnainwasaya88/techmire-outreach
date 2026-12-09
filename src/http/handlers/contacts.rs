use std::collections::BTreeMap;

use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};
use serde_json::{Map, Value, json};

use crate::actions::audit::{self, Entry};
use crate::actions::contacts::{self, ContactFilters, TagCache};
use crate::actions::{privacy, suppression};
use crate::models::{
    Contact, ContactActivity, ContactList, ContactListPolicy, ContactPolicy, ContactStatus, LawfulBasis,
    SubscriberType, Tag, User,
};
use crate::support::tenancy;

#[laravel::input]
#[validate(authorize(ContactPolicy::create))]
pub struct NewContact {
    #[transform(lowercase)]
    #[validate(required, email, max_length(255))]
    email: String,
    #[validate(max_length(255))]
    first_name: Option<String>,
    #[validate(max_length(255))]
    last_name: Option<String>,
    #[validate(max_length(255))]
    company: Option<String>,
    #[validate(max_length(255))]
    job_title: Option<String>,
    #[validate(max_length(255))]
    source: Option<String>,
    lawful_basis: Option<LawfulBasis>,
    subscriber_type: Option<SubscriberType>,
}

#[laravel::input]
#[validate(authorize(ContactPolicy::update, route("contact")))]
pub struct EditContact {
    #[validate(max_length(255))]
    first_name: Option<String>,
    #[validate(max_length(255))]
    last_name: Option<String>,
    #[validate(max_length(255))]
    company: Option<String>,
    #[validate(max_length(255))]
    job_title: Option<String>,
    #[validate(max_length(64))]
    phone: Option<String>,
    #[validate(max_length(255))]
    website: Option<String>,
    #[validate(max_length(255))]
    industry: Option<String>,
    #[validate(max_length(255))]
    city: Option<String>,
    #[validate(max_length(64))]
    country: Option<String>,
    #[validate(max_length(255))]
    source: Option<String>,
    lawful_basis: Option<LawfulBasis>,
    subscriber_type: Option<SubscriberType>,
    status: Option<ContactStatus>,
    #[validate(max_length(1000))]
    tags: Option<String>,
    list_ids: Option<Vec<u64>>,
    custom_fields: Option<BTreeMap<String, String>>,
}

fn blank_to_none(value: &Option<String>) -> Option<String> {
    value
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(filters): Query<ContactFilters>,
) -> laravel::Result<Page> {
    let organization_id = tenancy::organization_id(&user)?;

    let contacts = Contact::query()
        .filter(filters.condition(organization_id))
        .order_by(Contact::id.desc())
        .paginate(50)
        .await?
        .appends(&filters);

    let tags = Tag::query()
        .filter(Tag::organization_id.eq(organization_id))
        .order_by(Tag::name.asc())
        .get()
        .await?;
    let lists = ContactList::query()
        .filter(ContactList::in_organization(organization_id))
        .order_by(ContactList::name.asc())
        .get()
        .await?;
    let countries = distinct_values(organization_id, "country").await?;
    let industries = distinct_values(organization_id, "industry").await?;

    let can = json!({
        "create": user.can(ContactPolicy::create, ()).await?,
        "export": user.can(ContactPolicy::export, ()).await?,
        "createList": user.can(ContactListPolicy::create, ()).await?,
    });

    Ok(inertia::render(
        "Contacts/Index",
        props! { contacts, filters, tags, lists, countries, industries, can },
    ))
}

async fn distinct_values(organization_id: u64, column: &str) -> laravel::Result<Vec<String>> {
    let column = match column {
        "country" => Contact::country,
        _ => Contact::industry,
    };

    let values = Contact::query()
        .filter(Contact::in_organization(organization_id) & column.is_not_null())
        .group_by([column])
        .order_by(column.asc())
        .limit(200)
        .pluck(column)
        .await?;

    Ok(values.into_iter().flatten().filter(|value| !value.is_empty()).collect())
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    form: ValidRequest<NewContact>,
) -> laravel::Result<Redirect> {
    let organization_id = tenancy::organization_id(&user)?;
    let email = form.email.trim().to_owned();

    if let Some(entry) = suppression::find_for(organization_id, &email).await? {
        invalid!(email => format!(
            "This address is on the suppression list ({}), so it can't be added.",
            suppression::reason_label(entry.reason)
        ));
    }

    let created = create!(Contact {
        organization_id,
        email: &email,
        first_name: blank_to_none(&form.first_name),
        last_name: blank_to_none(&form.last_name),
        company: blank_to_none(&form.company),
        job_title: blank_to_none(&form.job_title),
        source: blank_to_none(&form.source).or(Some("Added manually".to_owned())),
        lawful_basis: form.lawful_basis.unwrap_or_default(),
        subscriber_type: form.subscriber_type.unwrap_or_default(),
        last_activity_at: Some(laravel::now().timestamp()),
    })
    .await;

    let contact = match created {
        Ok(contact) => contact,
        Err(error) if db::is_unique_violation(&error) => {
            invalid!(email => "This contact already exists.");
        }
        Err(error) => return Err(error),
    };

    contacts::log_activity(&contact, Some(user.id), "created", "Added manually.", None).await?;

    audit::record(
        form.request(),
        Entry::new("contact.created", &user)
            .on("contact", contact.id)
            .changes(json!({ "email": contact.email })),
    )
    .await?;

    Ok(redirect!(index).with("status", "Contact added."))
}

pub async fn show(Authenticated(user): Authenticated<User>, contact: Contact) -> laravel::Result<Page> {
    user.authorize(ContactPolicy::view, &contact).await?;

    let tags = contact.tags().query().order_by(Tag::name.asc()).get().await?;
    let lists = contact.lists().get().await?;
    let all_lists = ContactList::query()
        .filter(ContactList::in_organization(contact.organization_id))
        .order_by(ContactList::name.asc())
        .get()
        .await?;
    let activities = ContactActivity::query()
        .filter(ContactActivity::contact_id.eq(contact.id))
        .order_by(ContactActivity::id.desc())
        .limit(100)
        .get()
        .await?;
    let suppression = suppression::find_for(contact.organization_id, &contact.email).await?;
    let sendable = suppression::can_contact(&contact).await?;

    let can = json!({
        "update": user.can(ContactPolicy::update, &contact).await?,
        "exportData": user.can(ContactPolicy::export_data, &contact).await?,
        "delete": user.can(ContactPolicy::delete, &contact).await?,
    });

    Ok(inertia::render(
        "Contacts/Show",
        props! {
            contact,
            tags,
            lists,
            activities,
            suppression,
            sendable,
            can,
            "allLists" => all_lists,
        },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut contact: Contact,
    form: ValidRequest<EditContact>,
) -> laravel::Result<Redirect> {
    let status = form.status.unwrap_or(contact.status);
    let existing_suppression = suppression::find_for(contact.organization_id, &contact.email).await?;

    if status == ContactStatus::Active
        && contact.status != ContactStatus::Active
        && let Some(entry) = &existing_suppression
    {
        invalid!(status => format!(
            "This address is on the suppression list ({}). Remove it there before reactivating.",
            suppression::reason_label(entry.reason)
        ));
    }

    let custom_fields = form.custom_fields.as_ref().map(|fields| {
        let map: Map<String, Value> = fields
            .iter()
            .map(|(key, value)| (key.trim().to_owned(), value.trim().to_owned()))
            .filter(|(key, value)| !key.is_empty() && !value.is_empty())
            .take(50)
            .map(|(key, value)| {
                (
                    key.chars().take(64).collect(),
                    Value::String(value.chars().take(1000).collect()),
                )
            })
            .collect();
        map
    });

    let before = json!({
        "first_name": contact.first_name,
        "last_name": contact.last_name,
        "company": contact.company,
        "job_title": contact.job_title,
        "status": contact.status,
        "lawful_basis": contact.lawful_basis,
    });
    let previous_status = contact.status;

    update!(contact {
        first_name: blank_to_none(&form.first_name),
        last_name: blank_to_none(&form.last_name),
        company: blank_to_none(&form.company),
        job_title: blank_to_none(&form.job_title),
        phone: blank_to_none(&form.phone),
        website: blank_to_none(&form.website),
        industry: blank_to_none(&form.industry),
        city: blank_to_none(&form.city),
        country: blank_to_none(&form.country),
        source: blank_to_none(&form.source),
        lawful_basis: form.lawful_basis.unwrap_or(contact.lawful_basis),
        subscriber_type: form.subscriber_type.unwrap_or(contact.subscriber_type),
        status,
        custom_fields: match custom_fields {
            Some(map) if map.is_empty() => None,
            Some(map) => Some(Value::Object(map)),
            None => contact.custom_fields.clone(),
        },
        last_activity_at: Some(laravel::now().timestamp()),
    })
    .await?;

    if let Some(tags) = &form.tags {
        let mut cache = TagCache::load(contact.organization_id).await?;
        let ids = cache.ids(&contacts::split_tags(tags)).await?;
        contact.tags().sync(&ids).await?;
    }

    if let Some(list_ids) = &form.list_ids {
        let allowed: Vec<u64> = ContactList::query()
            .filter(ContactList::in_organization(contact.organization_id) & ContactList::id.is_in(list_ids.clone()))
            .pluck(ContactList::id)
            .await?;
        contact.lists().sync(&allowed).await?;
    }

    contacts::log_activity(&contact, Some(user.id), "updated", "Details updated.", None).await?;

    if status != previous_status
        && let Some(reason) = suppression::reason_for_status(status)
    {
        let added = suppression::add(
            contact.organization_id,
            crate::models::SuppressionKind::Email,
            &contact.email,
            reason,
            Some("Set on the contact page.".to_owned()),
            Some(user.id),
        )
        .await?;

        contacts::log_activity(
            &contact,
            Some(user.id),
            "opted_out",
            format!(
                "Marked {} and added to the suppression list.",
                suppression::reason_label(reason)
            ),
            None,
        )
        .await?;

        audit::record(
            form.request(),
            Entry::new("contact.opted_out", &user)
                .on("contact", contact.id)
                .changes(json!({ "status": status, "suppression_id": added.suppression.id })),
        )
        .await?;
    }

    audit::record(
        form.request(),
        Entry::new("contact.updated", &user)
            .on("contact", contact.id)
            .changes(json!({
                "before": before,
                "after": {
                    "first_name": contact.first_name,
                    "last_name": contact.last_name,
                    "company": contact.company,
                    "job_title": contact.job_title,
                    "status": contact.status,
                    "lawful_basis": contact.lawful_basis,
                },
            })),
    )
    .await?;

    Ok(redirect!(show, &contact).with("status", "Contact updated."))
}

/// Erases the contact (a data-subject deletion request), leaving only a suppression entry.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    contact: Contact,
    request: Request,
) -> laravel::Result<Redirect> {
    user.authorize(ContactPolicy::delete, &contact).await?;

    let id = contact.id;
    let suppression = privacy::erase(contact, Some(user.id)).await?;

    audit::record(
        &request,
        Entry::new("contact.erased", &user)
            .on("contact", id)
            .changes(json!({ "suppression_id": suppression.id })),
    )
    .await?;

    Ok(redirect!(index).with(
        "status",
        "Contact erased. The address stays on the suppression list so it is never emailed again.",
    ))
}

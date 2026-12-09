//! UK GDPR duties: a subject access export, erasure that still honours the opt-out, and
//! deleting contacts nobody has engaged with for the organization's retention period.

use laravel::db::{self, col};
use laravel::model::update;
use laravel::time::{Dates, ToSpan};
use serde_json::{Value, json};

use crate::actions::suppression;
use crate::models::{
    AuditLog, Contact, ContactActivity, ContactList, Organization, Suppression, SuppressionKind, SuppressionReason, Tag,
};

/// Everything held about one person, as one JSON document.
pub async fn export_data(contact: &Contact) -> laravel::Result<Value> {
    let tags: Vec<String> = Tag::query()
        .filter(
            Tag::id.is_in(
                db::table("contact_tag")
                    .select(["tag_id"])
                    .filter(col("contact_id").eq(contact.id)),
            ),
        )
        .pluck(Tag::name)
        .await?;

    let lists: Vec<String> = ContactList::query()
        .filter(
            ContactList::id.is_in(
                db::table("contact_contact_list")
                    .select(["contact_list_id"])
                    .filter(col("contact_id").eq(contact.id)),
            ),
        )
        .pluck(ContactList::name)
        .await?;

    let activities = ContactActivity::query()
        .filter(ContactActivity::contact_id.eq(contact.id))
        .order_by(ContactActivity::id.asc())
        .get()
        .await?;

    let suppression = suppression::find_for(contact.organization_id, &contact.email).await?;

    Ok(json!({
        "exported_at": laravel::now().timestamp(),
        "contact": contact,
        "tags": tags,
        "lists": lists,
        "activity": activities,
        "suppression": suppression,
    }))
}

/// Deletes the contact and everything linked to it, keeping only a suppression entry for the
/// address so the person is never imported and emailed again.
pub async fn erase(contact: Contact, user_id: Option<u64>) -> laravel::Result<Suppression> {
    let existing = Suppression::query()
        .filter(
            Suppression::in_organization(contact.organization_id)
                & Suppression::kind.eq(SuppressionKind::Email)
                & Suppression::value.eq(contact.email.as_str()),
        )
        .first()
        .await?;

    let suppression = match existing {
        Some(suppression) => suppression,
        None => {
            suppression::add(
                contact.organization_id,
                SuppressionKind::Email,
                &contact.email,
                SuppressionReason::DataDeletion,
                None,
                user_id,
            )
            .await?
            .suppression
        }
    };

    update!(AuditLog::query().filter(
        AuditLog::subject_type.eq("contact") & AuditLog::subject_id.eq(contact.id)
    ) {
        changes: None,
    })
    .await?;

    contact.delete().await?;

    Ok(suppression)
}

/// Deletes contacts with no activity for longer than their organization's retention period.
/// Returns how many were deleted. Suppression entries are kept: they're how an opt-out is honoured.
pub async fn purge_inactive() -> laravel::Result<u64> {
    let mut deleted = 0;

    for organization in Organization::all().await? {
        if organization.retention_months <= 0 {
            continue;
        }

        let cutoff = laravel::now()
            .minus(i64::from(organization.retention_months).months())
            .timestamp();

        let stale = Contact::query().filter(
            Contact::in_organization(organization.id)
                & ((Contact::last_activity_at.is_not_null() & Contact::last_activity_at.lt(cutoff))
                    | (Contact::last_activity_at.is_null() & Contact::created_at.lt(cutoff))),
        );

        let count = stale.delete().await?;

        if count > 0 {
            tracing::info!(
                organization = organization.id,
                count,
                "retention: deleted inactive contacts"
            );
        }
        deleted += count;
    }

    Ok(deleted)
}

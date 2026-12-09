use std::collections::HashSet;

use laravel::db;
use laravel::model::{create, update};
use serde_json::json;

use crate::actions::{contacts, enrollments};
use crate::models::{
    Contact, ContactStatus, EnrollmentStatus, Suppression, SuppressionKind, SuppressionReason, VerificationStatus,
};

/// Lowercases and trims a value, and works out whether it's an address or a whole domain.
pub fn normalize(value: &str) -> Option<(SuppressionKind, String)> {
    let value = value.trim().trim_matches(['<', '>', '"', '\'']).to_lowercase();
    let value = value.strip_prefix("mailto:").unwrap_or(&value);

    if value.is_empty() || value.len() > 255 || value.contains(char::is_whitespace) {
        return None;
    }

    if let Some(domain) = value.strip_prefix('@') {
        return valid_domain(domain).then(|| (SuppressionKind::Domain, domain.to_owned()));
    }

    match value.rsplit_once('@') {
        Some((local, domain)) if !local.is_empty() && valid_domain(domain) => {
            Some((SuppressionKind::Email, value.to_owned()))
        }
        Some(_) => None,
        None => valid_domain(value).then(|| (SuppressionKind::Domain, value.to_owned())),
    }
}

fn valid_domain(domain: &str) -> bool {
    domain.contains('.')
        && domain
            .split('.')
            .all(|label| !label.is_empty() && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
}

fn email_domain(email: &str) -> &str {
    email.rsplit_once('@').map_or("", |(_, domain)| domain)
}

/// The entry that blocks this address, by the address itself or its domain.
pub async fn find_for(organization_id: u64, email: &str) -> laravel::Result<Option<Suppression>> {
    let email = email.trim().to_lowercase();

    Suppression::query()
        .filter(
            Suppression::in_organization(organization_id)
                & ((Suppression::kind.eq(SuppressionKind::Email) & Suppression::value.eq(email.as_str()))
                    | (Suppression::kind.eq(SuppressionKind::Domain) & Suppression::value.eq(email_domain(&email)))),
        )
        .first()
        .await
}

/// Whether a campaign may enroll (or re-enroll) this contact.
pub async fn can_contact(contact: &Contact) -> laravel::Result<bool> {
    Ok(contact.status == ContactStatus::Active
        && contact.verification_status != VerificationStatus::Invalid
        && find_for(contact.organization_id, &contact.email).await?.is_none())
}

/// Every suppressed address and domain of an organization, for checking a whole import.
pub struct SuppressedSet {
    emails: HashSet<String>,
    domains: HashSet<String>,
}

impl SuppressedSet {
    pub async fn load(organization_id: u64) -> laravel::Result<Self> {
        let mut set = Self {
            emails: HashSet::new(),
            domains: HashSet::new(),
        };

        for suppression in Suppression::query()
            .filter(Suppression::in_organization(organization_id))
            .get()
            .await?
        {
            match suppression.kind {
                SuppressionKind::Email => set.emails.insert(suppression.value),
                SuppressionKind::Domain => set.domains.insert(suppression.value),
            };
        }

        Ok(set)
    }

    pub fn contains(&self, email: &str) -> bool {
        self.emails.contains(email) || self.domains.contains(email_domain(email))
    }
}

pub fn status_for(reason: SuppressionReason) -> ContactStatus {
    match reason {
        SuppressionReason::Unsubscribed | SuppressionReason::Complaint => ContactStatus::Unsubscribed,
        SuppressionReason::Bounced => ContactStatus::Bounced,
        _ => ContactStatus::DoNotContact,
    }
}

pub struct Added {
    pub suppression: Suppression,
    pub created: bool,
    pub contacts_updated: usize,
}

/// Adds an entry (or returns the existing one) and stops every matching contact.
pub async fn add(
    organization_id: u64,
    kind: SuppressionKind,
    value: &str,
    reason: SuppressionReason,
    note: Option<String>,
    user_id: Option<u64>,
) -> laravel::Result<Added> {
    let created = create!(Suppression {
        organization_id,
        value,
        kind,
        reason,
        note,
        created_by: user_id,
    })
    .await;

    let (suppression, created) = match created {
        Ok(suppression) => (suppression, true),
        Err(error) if db::is_unique_violation(&error) => {
            let existing = Suppression::query()
                .filter(
                    Suppression::in_organization(organization_id)
                        & Suppression::kind.eq(kind)
                        & Suppression::value.eq(value),
                )
                .first()
                .await?
                .ok_or(error)?;
            (existing, false)
        }
        Err(error) => return Err(error),
    };

    let matching = match kind {
        SuppressionKind::Email => Contact::email.eq(value),
        SuppressionKind::Domain => Contact::email.ends_with(format!("@{value}")),
    };

    let affected = Contact::query()
        .filter(Contact::in_organization(organization_id) & Contact::status.eq(ContactStatus::Active) & matching)
        .get()
        .await?;

    let status = status_for(reason);
    let contacts_updated = affected.len();

    for mut contact in affected {
        update!(contact { status }).await?;
        let ended = match reason {
            SuppressionReason::Bounced => EnrollmentStatus::Bounced,
            SuppressionReason::Unsubscribed => EnrollmentStatus::Unsubscribed,
            _ => EnrollmentStatus::Removed,
        };
        enrollments::stop_for_contact(contact.id, ended, &format!("Suppressed ({}).", reason_label(reason))).await?;
        contacts::log_activity(
            &contact,
            user_id,
            "suppressed",
            format!("Added to the suppression list ({}).", reason_label(reason)),
            Some(json!({ "suppression_id": suppression.id, "kind": kind, "value": value })),
        )
        .await?;
    }

    Ok(Added {
        suppression,
        created,
        contacts_updated,
    })
}

pub fn reason_label(reason: SuppressionReason) -> &'static str {
    match reason {
        SuppressionReason::Unsubscribed => "unsubscribed",
        SuppressionReason::Bounced => "bounced",
        SuppressionReason::Complaint => "spam complaint",
        SuppressionReason::DoNotContact => "do not contact",
        SuppressionReason::Manual => "added manually",
        SuppressionReason::DataDeletion => "data deleted on request",
    }
}

pub fn reason_for_status(status: ContactStatus) -> Option<SuppressionReason> {
    match status {
        ContactStatus::Active => None,
        ContactStatus::Unsubscribed => Some(SuppressionReason::Unsubscribed),
        ContactStatus::Bounced => Some(SuppressionReason::Bounced),
        ContactStatus::DoNotContact => Some(SuppressionReason::DoNotContact),
    }
}

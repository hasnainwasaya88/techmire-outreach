use laravel::prelude::*;
use serde_json::json;

use crate::actions::audit::{self, Entry};
use crate::actions::contacts::ContactFilters;
use crate::http::handlers::contact_verifications;
use crate::models::{Contact, ContactPolicy, User, VerificationStatus};
use crate::support::tenancy;
use crate::support::verification::Verifier;

const BATCH: u64 = 500;

/// Checks the unverified contacts matching the page's filters, up to one batch at a time.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Query(filters): Query<ContactFilters>,
    request: Request,
) -> laravel::Result<Redirect> {
    user.authorize(ContactPolicy::create, ()).await?;
    let organization_id = tenancy::organization_id(&user)?;

    let pending = Contact::query()
        .filter(filters.condition(organization_id) & Contact::verification_status.eq(VerificationStatus::Unverified))
        .order_by(Contact::id.asc())
        .limit(BATCH)
        .get()
        .await?;

    let mut verifier = Verifier::new();
    let mut counts = [0usize; 3];

    for mut contact in pending {
        let outcome = verifier.verify(&contact.email).await;
        counts[match outcome.status {
            VerificationStatus::Valid => 0,
            VerificationStatus::Risky => 1,
            _ => 2,
        }] += 1;
        contact_verifications::apply(&mut contact, outcome, Some(user.id)).await?;
    }

    let [valid, risky, invalid] = counts;
    let checked = valid + risky + invalid;

    audit::record(
        &request,
        Entry::new("contacts.verified", &user).changes(json!({ "valid": valid, "risky": risky, "invalid": invalid })),
    )
    .await?;

    let message = if checked == 0 {
        "No unverified contacts to check.".to_owned()
    } else {
        format!(
            "Checked {checked} addresses: {valid} valid, {risky} risky, {invalid} invalid. Invalid ones are left out of campaigns."
        )
    };

    Ok(Redirect::back().with("status", message))
}

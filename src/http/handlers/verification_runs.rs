use laravel::prelude::*;
use laravel::task;
use serde_json::json;

use crate::actions::audit::{self, Entry};
use crate::actions::contacts::ContactFilters;
use crate::jobs::VerifyContacts;
use crate::models::{Contact, ContactPolicy, User, VerificationStatus};
use crate::support::tenancy;

const MAX_PER_RUN: u64 = 10_000;
const BATCH: usize = 100;

/// Starts checks for the unverified contacts matching the page's filters, in the background.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Query(filters): Query<ContactFilters>,
    request: Request,
) -> laravel::Result<Redirect> {
    user.authorize(ContactPolicy::create, ()).await?;
    let organization_id = tenancy::organization_id(&user)?;

    let ids = Contact::query()
        .filter(filters.condition(organization_id) & Contact::verification_status.eq(VerificationStatus::Unverified))
        .order_by(Contact::id.asc())
        .limit(MAX_PER_RUN)
        .pluck(Contact::id)
        .await?;

    if ids.is_empty() {
        return Ok(Redirect::back().with("status", "No unverified contacts to check."));
    }

    // Runs in this process rather than on the queue: the database queue needs row locks with
    // SKIP LOCKED, which this MariaDB (10.4) lacks. Checks are idempotent, so if the app
    // restarts midway, clicking again picks up the rest.
    let jobs: Vec<_> = ids
        .chunks(BATCH)
        .map(|chunk| VerifyContacts {
            organization_id,
            user_id: Some(user.id),
            contact_ids: chunk.to_vec(),
        })
        .collect();
    task::background(async move {
        for job in jobs {
            job.dispatch_sync().await?;
        }
        Ok(())
    })?;

    audit::record(
        &request,
        Entry::new("contacts.verification_started", &user).changes(json!({ "contacts": ids.len() })),
    )
    .await?;

    Ok(Redirect::back().with(
        "status",
        format!(
            "Checking {} addresses in the background. Refresh in a minute or two to see the results in the Email check column; invalid ones are left out of campaigns.",
            ids.len()
        ),
    ))
}

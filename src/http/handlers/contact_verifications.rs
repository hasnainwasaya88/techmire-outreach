use laravel::model::update;
use laravel::prelude::*;

use crate::actions::contacts;
use crate::models::{Contact, ContactPolicy, User, VerificationStatus};
use crate::support::verification::{Outcome, Verifier};

pub async fn apply(contact: &mut Contact, outcome: Outcome, user_id: Option<u64>) -> laravel::Result<()> {
    let changed = contact.verification_status != outcome.status;

    update!(contact {
        verification_status: outcome.status,
        verification_reason: outcome.reason.clone(),
        verified_at: Some(laravel::now().timestamp()),
    })
    .await?;

    if changed {
        let label = match outcome.status {
            VerificationStatus::Valid => "valid",
            VerificationStatus::Risky => "risky",
            VerificationStatus::Invalid => "invalid",
            VerificationStatus::Unverified => "unverified",
        };
        let reason = outcome.reason.map(|reason| format!(" {reason}")).unwrap_or_default();
        contacts::log_activity(
            contact,
            user_id,
            "verified",
            format!("Email checked: {label}.{reason}"),
            None,
        )
        .await?;
    }

    Ok(())
}

pub async fn store(Authenticated(user): Authenticated<User>, mut contact: Contact) -> laravel::Result<Redirect> {
    user.authorize(ContactPolicy::update, &contact).await?;

    let outcome = Verifier::new().verify(&contact.email).await;
    apply(&mut contact, outcome, Some(user.id)).await?;

    Ok(Redirect::back().with("status", "Email checked."))
}

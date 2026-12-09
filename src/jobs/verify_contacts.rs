use laravel::queue::{Queueable, job};

use crate::http::handlers::contact_verifications;
use crate::models::{Contact, VerificationStatus};
use crate::support::verification::Verifier;

/// Checks a batch of contacts' addresses (syntax, domain, MX) in the background.
#[derive(Queueable)]
pub struct VerifyContacts {
    pub organization_id: u64,
    pub user_id: Option<u64>,
    pub contact_ids: Vec<u64>,
}

#[job(tries = 2, timeout = 10.minutes())]
impl VerifyContacts {
    async fn handle(self) -> laravel::Result<()> {
        let contacts = Contact::query()
            .filter(
                Contact::in_organization(self.organization_id)
                    & Contact::id.is_in(self.contact_ids.clone())
                    & Contact::verification_status.eq(VerificationStatus::Unverified),
            )
            .get()
            .await?;

        let mut verifier = Verifier::new();
        for mut contact in contacts {
            let outcome = verifier.verify(&contact.email).await;
            contact_verifications::apply(&mut contact, outcome, self.user_id).await?;
        }

        Ok(())
    }
}

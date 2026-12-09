mod common;

use app::jobs::VerifyContacts;
use app::models::{Contact, Role, VerificationStatus};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn contact_in(organization_id: u64, email: &str) -> laravel::Result<Contact> {
    create!(Contact::factory() { organization_id, email }).await
}

#[laravel::test]
async fn verify_unverified_runs_in_the_background_and_returns_at_once(app: Application) -> laravel::Result<()> {
    let school = common::organization("Techmire").await?;
    let user = common::member(&school, Role::OrgAdmin).await?;
    // Malformed addresses fail on syntax alone, so no DNS is needed.
    for n in 0..250 {
        contact_in(school.id, &format!("broken-{n}")).await?;
    }

    app.post("/contacts/verification-runs")
        .acting_as(&user)
        .from("/contacts")
        .await
        .assert_redirect_to("/contacts")
        .assert_session_has("status", "Checking 250 addresses in the background. Refresh in a minute or two to see the results in the Email check column; invalid ones are left out of campaigns.");

    for _ in 0..100 {
        let left = Contact::query()
            .filter(Contact::verification_status.eq(VerificationStatus::Unverified))
            .count()
            .await?;
        if left == 0 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    let invalid = Contact::query()
        .filter(Contact::verification_status.eq(VerificationStatus::Invalid))
        .count()
        .await?;
    assert_eq!(invalid, 250);

    Ok(())
}

#[laravel::test]
async fn the_verification_job_checks_only_its_organizations_unverified_contacts(
    _app: Application,
) -> laravel::Result<()> {
    let school = common::organization("Techmire").await?;
    let other = common::organization("Other").await?;
    let broken = contact_in(school.id, "not-an-email").await?;
    let theirs = contact_in(other.id, "also-broken").await?;

    VerifyContacts {
        organization_id: school.id,
        user_id: None,
        contact_ids: vec![broken.id, theirs.id],
    }
    .dispatch_sync()
    .await?;

    let broken = Contact::find_or_fail(broken.id).await?;
    assert_eq!(broken.verification_status, VerificationStatus::Invalid);
    assert!(broken.verified_at.is_some());
    let theirs = Contact::find_or_fail(theirs.id).await?;
    assert_eq!(theirs.verification_status, VerificationStatus::Unverified);

    Ok(())
}

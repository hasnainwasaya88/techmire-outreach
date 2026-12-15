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

mod results_files {
    use super::*;
    use app::actions::verification_imports::{classify, email_column, result_column};
    use app::models::AuditLog;
    use laravel::http::client::Attachment;

    fn headers(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn checker_verdicts_map_to_ours() {
        for valid in ["valid", "Deliverable", "OK", "good"] {
            assert_eq!(classify(valid), Some(VerificationStatus::Valid), "{valid}");
        }
        for invalid in [
            "invalid",
            "Undeliverable",
            "bad",
            "do_not_mail",
            "spamtrap",
            "abuse",
            "disposable",
        ] {
            assert_eq!(classify(invalid), Some(VerificationStatus::Invalid), "{invalid}");
        }
        for risky in [
            "catch_all",
            "Catch-All",
            "accept_all",
            "accept-all",
            "unknown",
            "risky",
            "unverifiable",
        ] {
            assert_eq!(classify(risky), Some(VerificationStatus::Risky), "{risky}");
        }
        assert_eq!(classify("maybe"), None);
    }

    #[test]
    fn columns_are_found_by_common_names_or_chosen() {
        // Email Awesome, ZeroBounce, NeverBounce, MillionVerifier.
        let awesome = headers(&["Email", "Validation Result", "Reason"]);
        assert_eq!(
            (email_column(&awesome, None), result_column(&awesome, None)),
            (Some(0), Some(1))
        );
        let zero = headers(&["email_address", "first", "ZB Status", "ZB Sub Status"]);
        assert_eq!(
            (email_column(&zero, None), result_column(&zero, None)),
            (Some(0), Some(2))
        );
        let never = headers(&["name", "email", "result"]);
        assert_eq!(
            (email_column(&never, None), result_column(&never, None)),
            (Some(1), Some(2))
        );
        let million = headers(&["EMAIL", "quality", "result"]);
        assert_eq!(result_column(&million, None), Some(2));

        let odd = headers(&["Address of person", "Verdict"]);
        assert_eq!(email_column(&odd, None), None);
        assert_eq!(email_column(&odd, Some(" address of PERSON ")), Some(0));
        assert_eq!(result_column(&odd, Some("verdict")), Some(1));
        assert_eq!(result_column(&odd, Some("nope")), None);
    }

    #[laravel::test]
    async fn uploading_results_updates_existing_contacts_only(app: Application) -> laravel::Result<()> {
        let school = common::organization("Techmire").await?;
        let other = common::organization("Elsewhere").await?;
        let user = common::member(&school, Role::OrgAdmin).await?;
        let good = contact_in(school.id, "head@good.sch.uk").await?;
        let bad = contact_in(school.id, "office@bad.sch.uk").await?;
        let catch_all = contact_in(school.id, "info@catchall.sch.uk").await?;
        // The same address in another organisation is not touched.
        let theirs = contact_in(other.id, "head@good.sch.uk").await?;

        let csv = "Email,Validation Result,Reason\n\
                   HEAD@good.sch.uk,Valid,\n\
                   office@bad.sch.uk,Invalid,Mailbox does not exist\n\
                   info@catchall.sch.uk,Catch-All,\n\
                   stranger@nowhere.sch.uk,Valid,\n\
                   odd@good.sch.uk,???,\n";
        app.post("/contacts/verification-imports")
            .acting_as(&user)
            .from("/contacts")
            .attach("file", Attachment::from_data(csv.as_bytes().to_vec(), "results.csv"))
            .form([("source", "Email Awesome")])
            .await
            .assert_redirect_to("/contacts")
            .assert_session_missing("errors");

        let status = |contact: Contact| async move { Contact::find_or_fail(contact.id).await };
        let good = status(good).await?;
        assert_eq!(good.verification_status, VerificationStatus::Valid);
        assert!(
            good.verification_reason
                .as_deref()
                .is_some_and(|reason| reason.starts_with("Email Awesome, "))
        );
        let bad = status(bad).await?;
        assert_eq!(bad.verification_status, VerificationStatus::Invalid);
        assert!(
            bad.verification_reason
                .as_deref()
                .is_some_and(|reason| reason.ends_with("Invalid (Mailbox does not exist)"))
        );
        assert_eq!(status(catch_all).await?.verification_status, VerificationStatus::Risky);
        assert_eq!(
            status(theirs).await?.verification_status,
            VerificationStatus::Unverified
        );

        // Nothing created for addresses that aren't contacts.
        assert!(
            Contact::first_where(Contact::email.eq("stranger@nowhere.sch.uk"))
                .await?
                .is_none()
        );

        let log = AuditLog::first_where(AuditLog::action.eq("contacts.verification_imported"))
            .await?
            .expect("audit entry");
        let changes = log.changes.expect("changes");
        assert_eq!(changes["summary"]["matched"], 3);
        assert_eq!(changes["summary"]["valid"], 1);
        assert_eq!(changes["summary"]["invalid"], 1);
        assert_eq!(changes["summary"]["risky"], 1);
        assert_eq!(changes["summary"]["not_found"], 1);
        assert_eq!(changes["summary"]["unrecognised"], 1);
        Ok(())
    }

    #[laravel::test]
    async fn an_unknown_layout_asks_for_the_column(app: Application) -> laravel::Result<()> {
        let school = common::organization("Techmire").await?;
        let user = common::member(&school, Role::OrgAdmin).await?;
        let contact = contact_in(school.id, "head@good.sch.uk").await?;
        let csv = "Contact,Verdict\nhead@good.sch.uk,deliverable\n";

        app.post("/contacts/verification-imports")
            .acting_as(&user)
            .from("/contacts")
            .attach("file", Attachment::from_data(csv.as_bytes().to_vec(), "results.csv"))
            .await
            .assert_redirect_back_with_errors(&["email_column"]);

        app.post("/contacts/verification-imports")
            .acting_as(&user)
            .from("/contacts")
            .attach("file", Attachment::from_data(csv.as_bytes().to_vec(), "results.csv"))
            .form([("email_column", "contact"), ("result_column", "Verdict")])
            .await
            .assert_redirect_to("/contacts")
            .assert_session_missing("errors");
        assert_eq!(
            Contact::find_or_fail(contact.id).await?.verification_status,
            VerificationStatus::Valid
        );
        Ok(())
    }
}

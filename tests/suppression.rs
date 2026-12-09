mod common;

use app::actions::{privacy, suppression};
use app::models::{
    AuditLog, Contact, ContactStatus, Role, Suppression, SuppressionKind, SuppressionReason, VerificationStatus,
};
use app::support::verification::{self, DomainMail};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::ToSpan;

async fn contact_in(organization_id: u64, email: &str) -> laravel::Result<Contact> {
    create!(Contact::factory() { organization_id, email }).await
}

#[test]
fn suppression_values_are_normalized() {
    assert_eq!(
        suppression::normalize(" Head@Oak.SCH.uk "),
        Some((SuppressionKind::Email, "head@oak.sch.uk".into()))
    );
    assert_eq!(
        suppression::normalize("@oak.sch.uk"),
        Some((SuppressionKind::Domain, "oak.sch.uk".into()))
    );
    assert_eq!(
        suppression::normalize("oak.sch.uk"),
        Some((SuppressionKind::Domain, "oak.sch.uk".into()))
    );
    assert_eq!(suppression::normalize("not valid"), None);
    assert_eq!(suppression::normalize("@"), None);
}

#[test]
fn email_verification_rules() {
    assert!(verification::check_syntax("head.teacher+x@oak.sch.uk").is_ok());
    for bad in [
        "no-at.sch.uk",
        "a..b@oak.sch.uk",
        "a@oak",
        "a@-oak.sch.uk",
        "a b@oak.sch.uk",
        "a@oak.123",
    ] {
        assert!(verification::check_syntax(bad).is_err(), "{bad}");
    }

    let outcome = |mail| verification::evaluate("a@oak.sch.uk", Some(mail)).status;
    assert_eq!(outcome(DomainMail::Mx), VerificationStatus::Valid);
    assert_eq!(outcome(DomainMail::AddressOnly), VerificationStatus::Risky);
    assert_eq!(outcome(DomainMail::Unknown), VerificationStatus::Risky);
    assert_eq!(outcome(DomainMail::Missing), VerificationStatus::Invalid);
    assert_eq!(outcome(DomainMail::NullMx), VerificationStatus::Invalid);
    assert_eq!(verification::evaluate("bad", None).status, VerificationStatus::Invalid);
}

#[laravel::test]
async fn suppressed_and_invalid_contacts_cannot_be_enrolled(_app: Application) -> laravel::Result<()> {
    let school = common::organization("Techmire").await?;
    let by_email = contact_in(school.id, "head@oak.sch.uk").await?;
    let by_domain = contact_in(school.id, "bursar@elm.sch.uk").await?;
    let mut invalid = contact_in(school.id, "x@ash.sch.uk").await?;
    let fine = contact_in(school.id, "y@ash.sch.uk").await?;
    update!(invalid {
        verification_status: VerificationStatus::Invalid
    })
    .await?;

    assert!(suppression::can_contact(&by_email).await?);

    suppression::add(
        school.id,
        SuppressionKind::Email,
        "head@oak.sch.uk",
        SuppressionReason::Unsubscribed,
        None,
        None,
    )
    .await?;
    let added = suppression::add(
        school.id,
        SuppressionKind::Domain,
        "elm.sch.uk",
        SuppressionReason::DoNotContact,
        None,
        None,
    )
    .await?;
    assert_eq!(added.contacts_updated, 1);

    let by_email = Contact::find_or_fail(by_email.id).await?;
    let by_domain = Contact::find_or_fail(by_domain.id).await?;
    assert_eq!(by_email.status, ContactStatus::Unsubscribed);
    assert_eq!(by_domain.status, ContactStatus::DoNotContact);

    assert!(!suppression::can_contact(&by_email).await?);
    assert!(!suppression::can_contact(&by_domain).await?);
    assert!(!suppression::can_contact(&invalid).await?);
    assert!(suppression::can_contact(&fine).await?);

    // Even with its status forced back to active, a suppressed address stays blocked.
    let mut forced = by_email;
    update!(forced {
        status: ContactStatus::Active
    })
    .await?;
    assert!(!suppression::can_contact(&forced).await?);

    Ok(())
}

#[laravel::test]
async fn a_suppressed_contact_cannot_be_reactivated_or_re_added(app: Application) -> laravel::Result<()> {
    let school = common::organization("Techmire").await?;
    let user = common::member(&school, Role::OrgAdmin).await?;
    let contact = contact_in(school.id, "head@oak.sch.uk").await?;

    app.put(format!("/contacts/{}", contact.id))
        .acting_as(&user)
        .json(serde_json::json!({ "status": "unsubscribed" }))
        .await
        .assert_redirect();

    assert!(suppression::find_for(school.id, "head@oak.sch.uk").await?.is_some());
    assert!(
        AuditLog::first_where(AuditLog::action.eq("contact.opted_out"))
            .await?
            .is_some()
    );

    app.put(format!("/contacts/{}", contact.id))
        .acting_as(&user)
        .json(serde_json::json!({ "status": "active" }))
        .await
        .assert_invalid(&["status"]);
    assert_eq!(
        Contact::find_or_fail(contact.id).await?.status,
        ContactStatus::Unsubscribed
    );

    contact.delete().await?;
    app.post("/contacts")
        .acting_as(&user)
        .form([("email", "head@oak.sch.uk")])
        .from("/contacts")
        .await
        .assert_redirect_back_with_errors(&["email"]);

    Ok(())
}

#[laravel::test]
async fn erasing_a_contact_leaves_only_a_suppression_entry(app: Application) -> laravel::Result<()> {
    let school = common::organization("Techmire").await?;
    let user = common::member(&school, Role::OrgAdmin).await?;

    app.post("/contacts")
        .acting_as(&user)
        .form([("email", "head@oak.sch.uk"), ("first_name", "Ann")])
        .await
        .assert_redirect();
    let contact = Contact::first_where(Contact::email.eq("head@oak.sch.uk"))
        .await?
        .expect("contact");

    app.get(format!("/contacts/{}/data-export", contact.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_see("\"first_name\": \"Ann\"");

    app.delete(format!("/contacts/{}", contact.id))
        .acting_as(&user)
        .await
        .assert_redirect();

    assert!(Contact::find(contact.id).await?.is_none());
    let entry = Suppression::first_where(Suppression::value.eq("head@oak.sch.uk"))
        .await?
        .expect("suppression kept");
    assert_eq!(entry.reason, SuppressionReason::DataDeletion);

    let created = AuditLog::first_where(AuditLog::action.eq("contact.created"))
        .await?
        .expect("audit");
    assert!(
        created.changes.is_none(),
        "the address is scrubbed from earlier audit entries"
    );

    // The deletion record itself can't be removed from the suppression list.
    app.delete(format!("/suppression/{}", entry.id))
        .acting_as(&user)
        .await
        .assert_redirect();
    assert!(Suppression::find(entry.id).await?.is_some());

    Ok(())
}

#[laravel::test]
async fn suppression_is_scoped_and_role_checked(app: Application) -> laravel::Result<()> {
    let school_a = common::organization("School A").await?;
    let school_b = common::organization("School B").await?;
    let admin = common::member(&school_a, Role::OrgAdmin).await?;
    let rep = common::member(&school_a, Role::SalesRep).await?;

    let theirs = create!(Suppression {
        organization_id: school_b.id,
        value: "theirs@b.sch.uk",
        reason: SuppressionReason::Manual,
    })
    .await?;
    let their_contact = contact_in(school_b.id, "c@b.sch.uk").await?;

    app.get("/suppression")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Suppressions/Index")
        .has_count("suppressions.data", 0);
    app.delete(format!("/suppression/{}", theirs.id))
        .acting_as(&admin)
        .await
        .assert_not_found();
    app.get(format!("/contacts/{}/data-export", their_contact.id))
        .acting_as(&admin)
        .await
        .assert_not_found();
    app.delete(format!("/contacts/{}", their_contact.id))
        .acting_as(&admin)
        .await
        .assert_not_found();

    app.get("/suppression").acting_as(&rep).await.assert_forbidden();
    app.post("/suppression")
        .acting_as(&rep)
        .form([("value", "x@y.sch.uk")])
        .await
        .assert_forbidden();

    // Suppressing an address in school A doesn't touch school B's contact.
    app.post("/suppression")
        .acting_as(&admin)
        .form([("value", "c@b.sch.uk")])
        .await
        .assert_redirect();
    assert_eq!(
        Contact::find_or_fail(their_contact.id).await?.status,
        ContactStatus::Active
    );

    Ok(())
}

#[laravel::test]
async fn contacts_and_exports_only_include_your_organization(app: Application) -> laravel::Result<()> {
    let school_a = common::organization("School A").await?;
    let school_b = common::organization("School B").await?;
    let user = common::member(&school_a, Role::OrgAdmin).await?;
    contact_in(school_a.id, "ours@a.sch.uk").await?;
    contact_in(school_b.id, "theirs@b.sch.uk").await?;

    app.get("/contacts")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("contacts.data", 1)
        .equals("contacts.data.0.email", "ours@a.sch.uk");

    app.get("/contacts/export")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_see("ours@a.sch.uk")
        .assert_dont_see("theirs@b.sch.uk");

    Ok(())
}

#[laravel::test]
async fn retention_deletes_only_inactive_contacts(app: Application) -> laravel::Result<()> {
    let school = common::organization("Techmire").await?;
    let stale = contact_in(school.id, "old@a.sch.uk").await?;
    let mut active = contact_in(school.id, "busy@a.sch.uk").await?;
    suppression::add(
        school.id,
        SuppressionKind::Email,
        "old@a.sch.uk",
        SuppressionReason::Unsubscribed,
        None,
        None,
    )
    .await?;

    app.travel(25.months());
    update!(active {
        last_activity_at: Some(laravel::now().timestamp())
    })
    .await?;

    let deleted = privacy::purge_inactive().await?;

    assert_eq!(deleted, 1);
    assert!(Contact::find(stale.id).await?.is_none());
    assert!(Contact::find(active.id).await?.is_some());
    assert!(
        suppression::find_for(school.id, "old@a.sch.uk").await?.is_some(),
        "opt-outs survive retention"
    );

    Ok(())
}

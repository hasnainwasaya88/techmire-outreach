mod common;

use app::actions::mailboxes::{self, MailboxPaused, Outcome};
use app::models::{AuditLog, Domain, EventLevel, Mailbox, MailboxEvent, MailboxStatus, MailboxUsage, Provider, Role};
use app::support::mail_provider::{self, ErrorKind, ProviderError};
use laravel::db;
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;

fn new_mailbox_form(email: &str, daily_limit: &str) -> Vec<(&'static str, String)> {
    vec![
        ("email", email.to_owned()),
        ("from_name", "Hasnain from Techmire".to_owned()),
        ("provider", "google".to_owned()),
        ("smtp_host", "smtp.gmail.com".to_owned()),
        ("smtp_port", "587".to_owned()),
        ("smtp_security", "starttls".to_owned()),
        ("smtp_password", "abcd efgh ijkl mnop".to_owned()),
        ("imap_host", "imap.gmail.com".to_owned()),
        ("imap_port", "993".to_owned()),
        ("imap_security", "ssl".to_owned()),
        ("daily_limit", daily_limit.to_owned()),
        ("min_gap_seconds", "120".to_owned()),
    ]
}

async fn mailbox_in(organization_id: u64, email: &str) -> laravel::Result<Mailbox> {
    create!(Mailbox::factory() {
        organization_id,
        email,
        smtp_password: "smtp-secret",
        imap_password: "imap-secret",
    })
    .await
}

#[laravel::test]
async fn mailbox_passwords_are_encrypted_at_rest_and_never_serialized(_app: Application) -> laravel::Result<()> {
    let organization = common::organization("School A").await?;
    let mailbox = mailbox_in(organization.id, "outreach@techmire.example").await?;

    let id = mailbox.id;
    let row = db::query!("SELECT smtp_password, imap_password FROM mailboxes WHERE id = {id}")
        .select_one()
        .await?
        .expect("mailbox row");
    let smtp: String = row.try_get("smtp_password")?;
    let imap: String = row.try_get("imap_password")?;
    assert!(!smtp.contains("smtp-secret"));
    assert!(!imap.contains("imap-secret"));

    let loaded = Mailbox::find_or_fail(id).await?;
    assert_eq!(loaded.smtp_password.as_deref().map(String::as_str), Some("smtp-secret"));
    assert_eq!(loaded.imap_password.as_deref().map(String::as_str), Some("imap-secret"));

    let json = serde_json::to_string(&loaded)?;
    assert!(!json.contains("smtp_password"));
    assert!(!json.contains("imap_password"));
    assert!(!json.contains("secret"));

    Ok(())
}

#[laravel::test]
async fn mailbox_pages_never_send_passwords_to_the_browser(app: Application) -> laravel::Result<()> {
    let organization = common::organization("School A").await?;
    let user = common::member(&organization, Role::OrgAdmin).await?;
    let mailbox = mailbox_in(organization.id, "outreach@techmire.example").await?;

    for path in [
        format!("/mailboxes/{}", mailbox.id),
        format!("/mailboxes/{}/edit", mailbox.id),
        "/mailboxes".to_owned(),
    ] {
        let response = app.get(path).acting_as(&user).await;
        let body = response.assert_ok().text().to_owned();
        assert!(!body.contains("smtp-secret"));
        assert!(!body.contains("imap-secret"));
        assert!(!body.contains("\"smtp_password\""));
        assert!(!body.contains("\"imap_password\""));
    }

    app.get(format!("/mailboxes/{}", mailbox.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("Mailboxes/Show")
        .equals("mailbox.has_smtp_password", true)
        .missing("mailbox.smtp_password")
        .missing("mailbox.imap_password");

    Ok(())
}

#[laravel::test]
async fn a_user_only_sees_their_own_organizations_mailboxes(app: Application) -> laravel::Result<()> {
    let school_a = common::organization("School A").await?;
    let school_b = common::organization("School B").await?;
    let user = common::member(&school_a, Role::OrgAdmin).await?;

    mailbox_in(school_a.id, "a@a.example").await?;
    mailbox_in(school_b.id, "b@b.example").await?;

    app.get("/mailboxes")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Mailboxes/Index")
        .has_count("mailboxes", 1)
        .equals("mailboxes.0.email", "a@a.example");

    Ok(())
}

#[laravel::test]
async fn another_organizations_mailbox_is_not_found_for_any_action(app: Application) -> laravel::Result<()> {
    let school_a = common::organization("School A").await?;
    let school_b = common::organization("School B").await?;
    let user = common::member(&school_a, Role::OrgAdmin).await?;
    let foreign = mailbox_in(school_b.id, "b@b.example").await?;
    let id = foreign.id;

    app.get(format!("/mailboxes/{id}"))
        .acting_as(&user)
        .await
        .assert_not_found();
    app.get(format!("/mailboxes/{id}/edit"))
        .acting_as(&user)
        .await
        .assert_not_found();
    app.put(format!("/mailboxes/{id}"))
        .acting_as(&user)
        .form(new_mailbox_form("b@b.example", "5"))
        .await
        .assert_not_found();
    app.post(format!("/mailboxes/{id}/connection-test"))
        .acting_as(&user)
        .await
        .assert_not_found();
    app.post(format!("/mailboxes/{id}/test-email"))
        .acting_as(&user)
        .form([("to", "me@a.example")])
        .await
        .assert_not_found();
    app.delete(format!("/mailboxes/{id}/activation"))
        .acting_as(&user)
        .await
        .assert_not_found();
    app.delete(format!("/mailboxes/{id}"))
        .acting_as(&user)
        .await
        .assert_not_found();

    let unchanged = Mailbox::find_or_fail(id).await?;
    assert_eq!(unchanged.daily_limit, 30);
    assert!(unchanged.is_active);

    Ok(())
}

#[laravel::test]
async fn connecting_a_mailbox_encrypts_its_password_links_its_domain_and_audits(
    app: Application,
) -> laravel::Result<()> {
    let school_a = common::organization("School A").await?;
    let user = common::member(&school_a, Role::CampaignManager).await?;
    let domain = create!(Domain::factory() { organization_id: school_a.id, name: "techmire.example" }).await?;

    app.post("/mailboxes")
        .acting_as(&user)
        .form(new_mailbox_form("Hasnain@Techmire.example", "40"))
        .await
        .assert_redirect();

    let mailbox = Mailbox::query()
        .filter(Mailbox::email.eq("hasnain@techmire.example"))
        .first_or_fail()
        .await?;
    assert_eq!(mailbox.organization_id, school_a.id);
    assert_eq!(mailbox.domain_id, Some(domain.id));
    assert_eq!(mailbox.provider, Provider::Google);
    assert_eq!(mailbox.status, MailboxStatus::Pending);
    assert_eq!(mailbox.daily_limit, 40);
    // The IMAP password defaults to the SMTP app password.
    assert_eq!(
        mailbox.imap_password.as_deref().map(String::as_str),
        Some("abcd efgh ijkl mnop")
    );

    let id = mailbox.id;
    let row = db::query!("SELECT smtp_password FROM mailboxes WHERE id = {id}")
        .select_one()
        .await?
        .expect("row");
    let stored: String = row.try_get("smtp_password")?;
    assert!(!stored.contains("abcd"));

    let audit = AuditLog::query()
        .filter(AuditLog::action.eq("mailbox.created") & AuditLog::subject_id.eq(id))
        .first_or_fail()
        .await?;
    assert!(!serde_json::to_string(&audit.changes)?.contains("abcd"));

    Ok(())
}

#[laravel::test]
async fn the_daily_limit_cannot_exceed_the_providers_ceiling(app: Application) -> laravel::Result<()> {
    let school_a = common::organization("School A").await?;
    let user = common::member(&school_a, Role::OrgAdmin).await?;

    app.post("/mailboxes")
        .from("/mailboxes/create")
        .acting_as(&user)
        .form(new_mailbox_form("a@a.example", "2001"))
        .await
        .assert_redirect_back_with_errors(&["daily_limit"]);

    assert_eq!(Mailbox::query().count().await?, 0);

    Ok(())
}

#[test]
fn provider_presets_carry_their_servers_and_ceilings() {
    let google = Provider::Google.preset();
    assert_eq!((google.smtp_host, google.smtp_port), ("smtp.gmail.com", 587));
    assert_eq!((google.imap_host, google.imap_port), ("imap.gmail.com", 993));
    assert_eq!(google.daily_ceiling, 2000);

    let microsoft = Provider::Microsoft.preset();
    assert_eq!(microsoft.smtp_host, "smtp.office365.com");
    assert_eq!(microsoft.imap_host, "outlook.office365.com");

    for provider in Provider::ALL {
        let preset = provider.preset();
        assert!(preset.recommended_daily_limit <= preset.daily_ceiling, "{provider:?}");
        assert!(preset.daily_ceiling > 0);
    }

    assert_eq!(Provider::Zoho.preset().daily_ceiling, 500);
}

#[test]
fn smtp_auth_codes_are_classified_as_auth_failures() {
    assert_eq!(mail_provider::smtp_code_kind(535), ErrorKind::Auth);
    assert_eq!(mail_provider::smtp_code_kind(534), ErrorKind::Auth);
    assert_eq!(mail_provider::smtp_code_kind(530), ErrorKind::Auth);
    assert_eq!(mail_provider::smtp_code_kind(550), ErrorKind::Rejected);
    assert_eq!(mail_provider::smtp_code_kind(421), ErrorKind::Connection);
}

#[laravel::test]
async fn an_auth_failure_pauses_the_mailbox_and_emails_admins(_app: Application) -> laravel::Result<()> {
    let school_a = common::organization("School A").await?;
    let admin = common::member(&school_a, Role::OrgAdmin).await?;
    let rep = common::member(&school_a, Role::SalesRep).await?;
    let mut mailbox = mailbox_in(school_a.id, "a@a.example").await?;
    let mail = mail::fake();

    let outcome = mailboxes::apply_connection_result(
        &mut mailbox,
        Err(ProviderError::new(
            ErrorKind::Auth,
            "SMTP: 535 5.7.8 Username and Password not accepted",
        )),
        Ok(()),
    )
    .await?;

    assert!(matches!(outcome, Outcome::Paused(_)));

    let paused = Mailbox::find_or_fail(mailbox.id).await?;
    assert_eq!(paused.status, MailboxStatus::Paused);
    assert!(paused.paused_at.is_some());
    assert!(paused.last_error.as_deref().unwrap_or_default().contains("535"));
    assert!(!paused.is_eligible());

    let kinds: Vec<String> = MailboxEvent::query()
        .filter(MailboxEvent::mailbox_id.eq(mailbox.id) & MailboxEvent::level.eq(EventLevel::Error))
        .pluck(MailboxEvent::kind)
        .await?;
    assert!(kinds.contains(&"auth_failure".to_owned()));
    assert!(kinds.contains(&"paused".to_owned()));

    mail.assert_sent_where::<MailboxPaused>(|sent| sent.has_to(&admin.email) && !sent.has_to(&rep.email));

    Ok(())
}

#[laravel::test]
async fn a_passing_test_connects_and_a_network_error_does_not_pause(_app: Application) -> laravel::Result<()> {
    let school_a = common::organization("School A").await?;
    let mut mailbox = mailbox_in(school_a.id, "a@a.example").await?;
    let mail = mail::fake();

    let outcome = mailboxes::apply_connection_result(
        &mut mailbox,
        Err(ProviderError::new(ErrorKind::Connection, "Timed out")),
        Ok(()),
    )
    .await?;
    assert!(matches!(outcome, Outcome::Failed(_)));
    assert_eq!(Mailbox::find_or_fail(mailbox.id).await?.status, MailboxStatus::Error);
    mail.assert_nothing_sent();

    let outcome = mailboxes::apply_connection_result(&mut mailbox, Ok(()), Ok(())).await?;
    assert_eq!(outcome, Outcome::Connected);

    let connected = Mailbox::find_or_fail(mailbox.id).await?;
    assert_eq!(connected.status, MailboxStatus::Connected);
    assert!(connected.last_error.is_none());
    assert!(connected.is_eligible());

    let eligible = Mailbox::query().filter(Mailbox::eligible()).count().await?;
    assert_eq!(eligible, 1);

    Ok(())
}

#[laravel::test]
async fn deactivating_a_mailbox_makes_it_ineligible(app: Application) -> laravel::Result<()> {
    let school_a = common::organization("School A").await?;
    let user = common::member(&school_a, Role::CampaignManager).await?;
    let mut mailbox = mailbox_in(school_a.id, "a@a.example").await?;
    mailboxes::apply_connection_result(&mut mailbox, Ok(()), Ok(())).await?;

    app.delete(format!("/mailboxes/{}/activation", mailbox.id))
        .acting_as(&user)
        .await
        .assert_redirect();
    assert!(!Mailbox::find_or_fail(mailbox.id).await?.is_eligible());

    app.post(format!("/mailboxes/{}/activation", mailbox.id))
        .acting_as(&user)
        .await
        .assert_redirect();
    assert!(Mailbox::find_or_fail(mailbox.id).await?.is_eligible());

    Ok(())
}

#[laravel::test]
async fn sends_are_counted_per_mailbox_per_day(_app: Application) -> laravel::Result<()> {
    let school_a = common::organization("School A").await?;
    let mailbox = mailbox_in(school_a.id, "a@a.example").await?;

    mailboxes::record_sent(&mailbox).await?;
    mailboxes::record_sent(&mailbox).await?;
    mailboxes::record_sent(&mailbox).await?;

    let rows = MailboxUsage::query()
        .filter(MailboxUsage::mailbox_id.eq(mailbox.id))
        .get()
        .await?;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].sent, 3);
    assert_eq!(rows[0].date, laravel::time::today());

    Ok(())
}

#[laravel::test]
async fn sales_reps_cannot_connect_or_change_mailboxes(app: Application) -> laravel::Result<()> {
    let school_a = common::organization("School A").await?;
    let rep = common::member(&school_a, Role::SalesRep).await?;
    let mailbox = mailbox_in(school_a.id, "a@a.example").await?;

    app.get(format!("/mailboxes/{}", mailbox.id))
        .acting_as(&rep)
        .await
        .assert_ok();
    app.get("/mailboxes/create").acting_as(&rep).await.assert_forbidden();
    app.post("/mailboxes")
        .acting_as(&rep)
        .form(new_mailbox_form("r@a.example", "10"))
        .await
        .assert_forbidden();
    app.post(format!("/mailboxes/{}/connection-test", mailbox.id))
        .acting_as(&rep)
        .await
        .assert_forbidden();
    app.delete(format!("/mailboxes/{}", mailbox.id))
        .acting_as(&rep)
        .await
        .assert_forbidden();

    Ok(())
}

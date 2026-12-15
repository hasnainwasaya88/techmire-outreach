mod common;

use app::models::{AuditLog, Membership, Role, RolePermission, User, Workspace};
use laravel::auth::{ResetPasswordEmail, VerificationEmail};
use laravel::mail;
use laravel::testing::prelude::*;

#[laravel::test]
async fn registration_creates_an_organization_and_makes_the_user_its_admin(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();

    app.post("/register")
        .form([
            ("name", "Hasnain"),
            ("organization", "Techmire Solutions"),
            ("email", "Owner@Techmire.example"),
            ("password", "correct-horse-battery"),
            ("password_confirmation", "correct-horse-battery"),
        ])
        .await
        .assert_redirect_to("/dashboard")
        .assert_authenticated();

    let user = User::first_where(User::email.eq("owner@techmire.example"))
        .await?
        .expect("user");
    let organization_id = user.current_organization_id.expect("current organization");

    let membership = Membership::first_where(Membership::user_id.eq(user.id))
        .await?
        .expect("membership");
    assert_eq!(membership.organization_id, organization_id);
    assert_eq!(membership.role, Role::OrgAdmin);

    assert!(
        Workspace::first_where(Workspace::organization_id.eq(organization_id) & Workspace::is_default.eq(true))
            .await?
            .is_some()
    );
    assert!(
        RolePermission::query()
            .filter(RolePermission::organization_id.eq(organization_id))
            .count()
            .await?
            > 0
    );

    mail.assert_queued::<VerificationEmail>();

    Ok(())
}

#[laravel::test]
async fn registration_rejects_a_taken_email(app: Application) -> laravel::Result<()> {
    let existing = User::factory().create().await?;

    app.post("/register")
        .from("/register")
        .form([
            ("name", "Someone"),
            ("organization", "Another School"),
            ("email", existing.email.as_str()),
            ("password", "correct-horse-battery"),
            ("password_confirmation", "correct-horse-battery"),
        ])
        .await
        .assert_redirect_back_with_errors(&["email"])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn users_can_log_in_and_the_login_is_audited(app: Application) -> laravel::Result<()> {
    let organization = common::organization("School A").await?;
    let user = common::member(&organization, Role::OrgAdmin).await?;

    app.post("/login")
        .form([("email", user.email.as_str()), ("password", "password")])
        .await
        .assert_redirect_to("/dashboard")
        .assert_authenticated_as(&user);

    let log = AuditLog::first_where(AuditLog::action.eq("auth.login"))
        .await?
        .expect("login audited");
    assert_eq!(log.user_id, Some(user.id));
    assert_eq!(log.organization_id, Some(organization.id));

    Ok(())
}

#[laravel::test]
async fn a_wrong_password_is_rejected(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/login")
        .from("/login")
        .form([("email", user.email.as_str()), ("password", "wrong")])
        .await
        .assert_redirect_back_with_errors(&["email"])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn login_is_throttled_after_five_failures(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    for _ in 0..5 {
        app.post("/login")
            .form([("email", user.email.as_str()), ("password", "wrong")])
            .await;
    }

    app.post("/login")
        .form([("email", user.email.as_str()), ("password", "password")])
        .await
        .assert_too_many_requests();

    Ok(())
}

#[laravel::test]
async fn guests_are_sent_to_the_login_page(app: Application) {
    app.get("/dashboard").await.assert_redirect_to("/login");
    app.get("/contacts").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn unverified_users_must_verify_their_email(app: Application) -> laravel::Result<()> {
    let user = User::factory().unverified().create().await?;

    app.get("/dashboard")
        .acting_as(&user)
        .await
        .assert_redirect_to("/verify-email");

    Ok(())
}

#[laravel::test]
async fn users_can_verify_their_email(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = User::factory().unverified().create().await?;

    app.post("/verify-email").acting_as(&user).await.assert_redirect();

    let emails = mail.queued::<VerificationEmail>();
    let link = &emails[0].mailable().url;

    app.get(link).acting_as(&user).await.assert_redirect_to("/dashboard");

    assert!(User::find_or_fail(user.id).await?.email_verified_at.is_some());

    Ok(())
}

#[laravel::test]
async fn users_can_log_out_and_it_is_audited(app: Application) -> laravel::Result<()> {
    let organization = common::organization("School A").await?;
    let user = common::member(&organization, Role::OrgAdmin).await?;

    app.post("/logout")
        .acting_as(&user)
        .await
        .assert_redirect_to("/login")
        .assert_guest();

    assert!(
        AuditLog::first_where(AuditLog::action.eq("auth.logout"))
            .await?
            .is_some()
    );

    Ok(())
}

#[laravel::test]
async fn forgot_password_sends_nothing_when_no_mailbox_can_send_it(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = User::factory().create().await?;

    app.post("/forgot-password")
        .form([("email", user.email.as_str())])
        .await
        .assert_redirect();

    // The `log` mailer would write the link to the log file, so nothing goes through it.
    assert!(mail.queued::<ResetPasswordEmail>().is_empty());

    Ok(())
}

fn app_with_registration_closed() -> Application {
    app::testing::configure()
        .with_env("REGISTRATION_OPEN", "false")
        .create()
}

#[laravel::test(app = app_with_registration_closed)]
async fn registration_can_be_closed(app: Application) -> laravel::Result<()> {
    app.get("/register").await.assert_not_found();
    app.post("/register")
        .form([
            ("name", "Stranger"),
            ("organization", "Someone Else"),
            ("email", "stranger@example.com"),
            ("password", "correct-horse-battery"),
            ("password_confirmation", "correct-horse-battery"),
        ])
        .await
        .assert_not_found()
        .assert_guest();

    assert!(
        User::first_where(User::email.eq("stranger@example.com"))
            .await?
            .is_none()
    );

    Ok(())
}

/// Behind a reverse proxy that terminates TLS but doesn't send X-Forwarded-Proto, the app sees
/// plain http. Redirects must still stay on https when APP_URL is https, or browsers block them
/// and logins and forms seem to hang.
#[test]
fn redirects_stay_on_https_behind_a_proxy_that_does_not_say_so() {
    use app::http::middleware::secure_location;
    let app_url = "https://outreach.techmiresolutions.com";
    let fixed = |location| secure_location(location, app_url);

    assert_eq!(
        fixed("http://outreach.techmiresolutions.com/login").as_deref(),
        Some("https://outreach.techmiresolutions.com/login")
    );
    assert_eq!(
        fixed("http://outreach.techmiresolutions.com/contacts?page=2").as_deref(),
        Some("https://outreach.techmiresolutions.com/contacts?page=2")
    );
    assert_eq!(
        fixed("http://outreach.techmiresolutions.com").as_deref(),
        Some("https://outreach.techmiresolutions.com")
    );
    // Already https, relative, another site, or a look-alike host: left alone.
    assert_eq!(fixed("https://outreach.techmiresolutions.com/login"), None);
    assert_eq!(fixed("/dashboard"), None);
    assert_eq!(fixed("http://example.com/x"), None);
    assert_eq!(fixed("http://outreach.techmiresolutions.com.evil.example/x"), None);
    // An http app leaves everything alone.
    assert_eq!(secure_location("http://localhost/login", "http://localhost"), None);
}

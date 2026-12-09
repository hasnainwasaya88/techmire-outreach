mod common;

use app::models::{Mailbox, MailboxStatus, Role};
use app::support::mail_provider;
use laravel::model::{create, update};
use laravel::testing::prelude::*;

#[laravel::test]
async fn an_admin_sends_a_teammate_their_access_email_from_their_own_mailbox(app: Application) -> laravel::Result<()> {
    let organization = common::organization("Techmire").await?;
    let admin = common::member(&organization, Role::OrgAdmin).await?;
    let intern = common::member(&organization, Role::CampaignManager).await?;
    let mut mailbox = create!(Mailbox::factory() {
        organization_id: organization.id,
        email: intern.email.clone(),
        smtp_password: "secret",
    })
    .await?;
    update!(mailbox {
        status: MailboxStatus::Connected,
        is_active: true
    })
    .await?;
    mail_provider::fake::install(&intern.email);
    let url = format!("/members/{}/access-email", intern.id);

    app.post(&url).acting_as(&intern).await.assert_forbidden();
    app.post(&url)
        .acting_as(&admin)
        .from("/settings")
        .await
        .assert_redirect();

    let sent = mail_provider::fake::sent(&intern.email);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].to, intern.email);
    assert_eq!(sent[0].subject, "Your access to Techmire Outreach");
    assert!(sent[0].text.contains(&format!("Your login email: {}", intern.email)));

    // The link in the email really resets the password.
    let link = sent[0]
        .text
        .lines()
        .find(|line| line.contains("/reset-password/"))
        .expect("reset link");
    let path = &link[link.find("/reset-password/").expect("path")..];
    let token = path["/reset-password/".len()..].split('?').next().expect("token");
    app.post("/reset-password")
        .form([
            ("token", token),
            ("email", intern.email.as_str()),
            ("password", "a-long-new-password-42"),
            ("password_confirmation", "a-long-new-password-42"),
        ])
        .await
        .assert_session_missing("errors");

    Ok(())
}

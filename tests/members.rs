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
    connected_mailbox(organization.id, &intern.email).await?;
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

async fn connected_mailbox(organization_id: u64, email: &str) -> laravel::Result<Mailbox> {
    let mut mailbox = create!(Mailbox::factory() {
        organization_id: organization_id,
        email: email.to_owned(),
        smtp_password: "secret",
    })
    .await?;
    update!(mailbox {
        status: MailboxStatus::Connected,
        is_active: true
    })
    .await?;
    mail_provider::fake::install(email);
    Ok(mailbox)
}

fn reset_token(text: &str) -> String {
    let line = text
        .lines()
        .find(|line| line.contains("/reset-password/"))
        .expect("reset link");
    let path = &line[line.find("/reset-password/").expect("path") + "/reset-password/".len()..];
    path.split('?').next().expect("token").to_owned()
}

#[laravel::test]
async fn forgot_password_emails_the_link_from_the_members_own_mailbox(app: Application) -> laravel::Result<()> {
    let organization = common::organization("Techmire").await?;
    let intern = common::member(&organization, Role::CampaignManager).await?;
    connected_mailbox(organization.id, &intern.email).await?;

    app.post("/forgot-password")
        .form([("email", intern.email.as_str())])
        .await
        .assert_redirect();

    let sent = mail_provider::fake::sent(&intern.email);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].to, intern.email);
    assert_eq!(sent[0].subject, "Reset your Techmire Outreach password");

    app.post("/reset-password")
        .form([
            ("token", reset_token(&sent[0].text).as_str()),
            ("email", intern.email.as_str()),
            ("password", "a-long-new-password-42"),
            ("password_confirmation", "a-long-new-password-42"),
        ])
        .await
        .assert_redirect_to("/login");
    app.post("/login")
        .form([("email", intern.email.as_str()), ("password", "a-long-new-password-42")])
        .await
        .assert_authenticated();

    Ok(())
}

#[laravel::test]
async fn forgot_password_falls_back_to_an_admins_mailbox(app: Application) -> laravel::Result<()> {
    let organization = common::organization("Techmire").await?;
    let admin = common::member(&organization, Role::OrgAdmin).await?;
    let intern = common::member(&organization, Role::CampaignManager).await?;
    connected_mailbox(organization.id, &admin.email).await?;

    app.post("/forgot-password")
        .form([("email", intern.email.as_str())])
        .await
        .assert_redirect();

    let sent = mail_provider::fake::sent(&admin.email);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].to, intern.email);

    Ok(())
}

#[laravel::test]
async fn admins_see_the_team_with_sign_ins_and_password_status(app: Application) -> laravel::Result<()> {
    let organization = common::organization("Techmire").await?;
    let admin = common::member(&organization, Role::OrgAdmin).await?;
    let intern = common::member(&organization, Role::CampaignManager).await?;
    connected_mailbox(organization.id, &intern.email).await?;

    let row = |members: &[serde_json::Value], email: &str| {
        members
            .iter()
            .find(|member| member["email"] == email)
            .cloned()
            .expect("member row")
    };
    let intern_email = intern.email.clone();
    app.get("/settings")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("members", 2)
        .satisfies("members", |members: Vec<serde_json::Value>| {
            let intern = row(&members, &intern_email);
            intern["password_set"] == false && intern["last_login"].is_null() && intern["role"] == "campaign_manager"
        });

    // The intern sets their password from the access email.
    app.post(format!("/members/{}/access-email", intern.id))
        .acting_as(&admin)
        .from("/settings")
        .await
        .assert_redirect();
    let sent = mail_provider::fake::sent(&intern.email);
    app.post("/reset-password")
        .form([
            ("token", reset_token(&sent[0].text).as_str()),
            ("email", intern.email.as_str()),
            ("password", "a-long-new-password-42"),
            ("password_confirmation", "a-long-new-password-42"),
        ])
        .await
        .assert_redirect_to("/login");

    let intern_email = intern.email.clone();
    app.get("/settings")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .satisfies("members", |members: Vec<serde_json::Value>| {
            row(&members, &intern_email)["password_set"] == true
        });

    // Interns don't get the team list.
    app.get("/settings")
        .acting_as(&intern)
        .await
        .assert_inertia()
        .has_count("members", 0);

    Ok(())
}

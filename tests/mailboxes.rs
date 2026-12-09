use app::models::{Mailbox, Organization};
use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn mailbox_passwords_are_encrypted_at_rest_and_never_serialized(_app: Application) -> laravel::Result<()> {
    let organization = Organization::factory().create().await?;

    let mailbox = create!(Mailbox {
        organization_id: organization.id,
        email: "outreach@techmire.example",
        smtp_password: "smtp-secret",
        imap_password: "imap-secret",
    })
    .await?;

    let id = mailbox.id;
    let row = db::query!("SELECT smtp_password, imap_password FROM mailboxes WHERE id = {id}")
        .select_one()
        .await?
        .expect("mailbox row");
    let stored: String = row.try_get("smtp_password")?;
    assert!(!stored.contains("smtp-secret"));

    let loaded = Mailbox::find_or_fail(id).await?;
    assert_eq!(loaded.smtp_password.as_deref().map(String::as_str), Some("smtp-secret"));

    let json = serde_json::to_string(&loaded)?;
    assert!(!json.contains("smtp_password"));
    assert!(!json.contains("imap_password"));
    assert!(!json.contains("secret"));

    Ok(())
}

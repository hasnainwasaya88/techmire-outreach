use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::json;

use crate::actions::audit::{self, Entry};
use crate::actions::mailboxes;
use crate::models::{EventLevel, Mailbox, MailboxPolicy, User};
use crate::support::mail_provider::{MailProvider, OutgoingEmail, SmtpImap};

#[laravel::input]
#[validate(authorize(MailboxPolicy::connect, route("mailbox")))]
pub struct TestEmail {
    #[transform(lowercase)]
    #[validate(required, email, max_length(255))]
    to: String,
}

/// Sends a short test email from the mailbox to an address the user chose.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    mut mailbox: Mailbox,
    form: ValidRequest<TestEmail>,
) -> laravel::Result<Redirect> {
    let email = OutgoingEmail {
        to: form.to.clone(),
        subject: format!("Test email from {}", mailbox.email),
        text: format!(
            "This is a test email from Techmire Outreach, sent by {} through {}.\n\nIf you can read this, sending works.",
            user.name, mailbox.email
        ),
        ..Default::default()
    };

    let sent = match SmtpImap::for_mailbox(&mailbox) {
        Ok(provider) => provider.send(&email).await,
        Err(error) => Err(error),
    };

    audit::record(
        form.request(),
        Entry::new("mailbox.test_email_sent", &user)
            .on("mailbox", mailbox.id)
            .changes(json!({ "to": form.to, "ok": sent.is_ok() })),
    )
    .await?;

    match sent {
        Ok(_) => {
            mailboxes::record_sent(&mailbox).await?;
            mailboxes::record_event(
                &mailbox,
                "test_email",
                EventLevel::Info,
                format!("Test email sent to {}.", form.to),
            )
            .await?;

            Ok(Redirect::back().with("status", format!("Test email sent to {}.", form.to)))
        }
        Err(error) if error.is_auth() => {
            mailboxes::pause_for_auth_failure(&mut mailbox, &error.message).await?;

            Ok(Redirect::back().with(
                "error",
                format!("The provider rejected the login, so the mailbox is paused and admins were emailed. {error}"),
            ))
        }
        Err(error) => {
            mailboxes::record_event(
                &mailbox,
                "test_email",
                EventLevel::Error,
                format!("Test email to {} failed: {error}", form.to),
            )
            .await?;

            Ok(Redirect::back().with("error", format!("The test email failed. {error}")))
        }
    }
}

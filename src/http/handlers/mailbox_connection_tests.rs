use laravel::prelude::*;
use serde_json::json;

use crate::actions::audit::{self, Entry};
use crate::actions::mailboxes::{self, Outcome};
use crate::models::{Mailbox, MailboxPolicy, User};
use crate::support::mail_provider::{MailProvider, SmtpImap};

/// Logs in to the mailbox's SMTP and IMAP servers (selecting INBOX) and records the result.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    mut mailbox: Mailbox,
    request: Request,
) -> laravel::Result<Redirect> {
    user.authorize(MailboxPolicy::connect, &mailbox).await?;

    let (smtp, imap) = match SmtpImap::for_mailbox(&mailbox) {
        Ok(provider) => tokio::join!(provider.test_smtp(), provider.test_imap()),
        Err(error) => (Err(error.clone()), Err(error)),
    };

    let outcome = mailboxes::apply_connection_result(&mut mailbox, smtp, imap).await?;

    audit::record(
        &request,
        Entry::new("mailbox.connection_tested", &user)
            .on("mailbox", mailbox.id)
            .changes(json!({ "status": mailbox.status })),
    )
    .await?;

    Ok(match outcome {
        Outcome::Connected => Redirect::back().with("status", "Connected: SMTP and IMAP logins work."),
        Outcome::Failed(message) => Redirect::back().with("error", format!("Connection failed. {message}")),
        Outcome::Paused(message) => Redirect::back().with(
            "error",
            format!("The provider rejected the login, so the mailbox is paused and admins were emailed. {message}"),
        ),
    })
}

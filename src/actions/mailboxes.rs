use laravel::db;
use laravel::mail::{self, Address, Mailable, Message};
use laravel::model::{create, update};

use crate::models::{EventLevel, Mailbox, MailboxEvent, MailboxStatus, MailboxUsage, Membership, Role, User};
use crate::support::mail_provider::ProviderError;

pub async fn record_event(
    mailbox: &Mailbox,
    kind: &str,
    level: EventLevel,
    message: impl Into<String>,
) -> laravel::Result<MailboxEvent> {
    create!(MailboxEvent {
        organization_id: mailbox.organization_id,
        mailbox_id: mailbox.id,
        kind,
        level,
        message: message.into(),
        created_at: laravel::now(),
    })
    .await
}

/// What a connection test concluded, for the flash message.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Connected,
    Failed(String),
    Paused(String),
}

/// Saves the result of testing a mailbox's SMTP and IMAP logins. A rejected password pauses
/// the mailbox so campaigns stop using it, and its organization's admins are emailed.
pub async fn apply_connection_result(
    mailbox: &mut Mailbox,
    smtp: Result<(), ProviderError>,
    imap: Result<(), ProviderError>,
) -> laravel::Result<Outcome> {
    let errors: Vec<ProviderError> = [smtp, imap].into_iter().filter_map(Result::err).collect();

    if errors.is_empty() {
        update!(mailbox {
            status: MailboxStatus::Connected,
            last_error: None::<String>,
            last_checked_at: laravel::now(),
            paused_at: None::<laravel::time::Timestamp>,
        })
        .await?;
        record_event(
            mailbox,
            "connection_test",
            EventLevel::Info,
            "SMTP and IMAP logins succeeded.",
        )
        .await?;

        return Ok(Outcome::Connected);
    }

    let message = errors.iter().map(ToString::to_string).collect::<Vec<_>>().join(" ");

    if errors.iter().any(ProviderError::is_auth) {
        return pause_for_auth_failure(mailbox, &message)
            .await
            .map(|()| Outcome::Paused(message));
    }

    update!(mailbox {
        status: MailboxStatus::Error,
        last_error: message.clone(),
        last_checked_at: laravel::now(),
    })
    .await?;
    record_event(mailbox, "connection_test", EventLevel::Error, message.clone()).await?;

    Ok(Outcome::Failed(message))
}

pub async fn pause_for_auth_failure(mailbox: &mut Mailbox, message: &str) -> laravel::Result<()> {
    update!(mailbox {
        status: MailboxStatus::Paused,
        last_error: message,
        last_checked_at: laravel::now(),
        paused_at: laravel::now(),
    })
    .await?;

    record_event(mailbox, "auth_failure", EventLevel::Error, message).await?;
    record_event(
        mailbox,
        "paused",
        EventLevel::Error,
        "Paused automatically: the provider rejected the login.",
    )
    .await?;

    notify_admins(mailbox, message).await
}

async fn notify_admins(mailbox: &Mailbox, reason: &str) -> laravel::Result<()> {
    let admin_ids: Vec<u64> = Membership::query()
        .filter(
            Membership::organization_id.eq(mailbox.organization_id)
                & Membership::role.is_in([Role::OrgAdmin, Role::SuperAdmin]),
        )
        .pluck(Membership::user_id)
        .await?;

    let admins = User::query().filter(User::id.is_in(admin_ids)).get().await?;

    if admins.is_empty() {
        return Ok(());
    }

    let alert = MailboxPaused {
        email: mailbox.email.clone(),
        reason: reason.to_owned(),
    };

    if let Err(error) = mail::to(admins.iter().map(Address::from).collect::<Vec<_>>())
        .send(alert)
        .await
    {
        tracing::warn!(mailbox = mailbox.id, %error, "couldn't email admins about a paused mailbox");
    }

    Ok(())
}

pub struct MailboxPaused {
    pub email: String,
    pub reason: String,
}

impl Mailable for MailboxPaused {
    fn build(&self) -> laravel::Result<Message> {
        Ok(Message::new()
            .subject(format!("Mailbox paused: {}", self.email))
            .text(format!(
                "Techmire Outreach paused {email} because its provider rejected the login.\n\n\
             Error: {reason}\n\n\
             Campaigns won't send from this mailbox until it's fixed. Update its app password, \
             then use \"Test connection\" on the mailbox page to resume it.",
                email = self.email,
                reason = self.reason,
            )))
    }
}

/// Counts one email sent today against the mailbox's usage.
pub async fn record_sent(mailbox: &Mailbox) -> laravel::Result<()> {
    let today = laravel::time::today();
    let existing = MailboxUsage::query()
        .filter(MailboxUsage::mailbox_id.eq(mailbox.id) & MailboxUsage::date.eq(today))
        .first()
        .await?;

    let mut usage = match existing {
        Some(usage) => usage,
        None => {
            let created = create!(MailboxUsage {
                organization_id: mailbox.organization_id,
                mailbox_id: mailbox.id,
                date: today,
            })
            .await;

            match created {
                Ok(usage) => usage,
                Err(error) if db::is_unique_violation(&error) => {
                    MailboxUsage::query()
                        .filter(MailboxUsage::mailbox_id.eq(mailbox.id) & MailboxUsage::date.eq(today))
                        .first_or_fail()
                        .await?
                }
                Err(error) => return Err(error),
            }
        }
    };

    update!(usage { sent += 1 }).await?;

    Ok(())
}

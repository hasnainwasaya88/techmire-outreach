//! Set-password emails (the welcome "access" email and Forgot password). The app has no mail
//! server of its own, so they go out through a connected mailbox: the member's own, or failing
//! that an admin's. The link is never logged.

use std::sync::{Arc, Mutex, PoisonError};

use laravel::auth::Passwords;
use laravel::prelude::*;

use crate::http::handlers::passwords;
use crate::models::{Mailbox, Membership, Role, User};
use crate::support::mail_provider::{self, OutgoingEmail};

pub enum Sent {
    /// The provider's reply, such as "250 2.0.0 OK".
    Accepted(String),
    /// A link went out less than a minute ago, so nothing was sent.
    TooSoon,
}

/// The mailbox to send a member's password email from, if any can.
pub async fn sender_for(member: &User) -> laravel::Result<Option<Mailbox>> {
    let Some(organization_id) = member.current_organization_id else {
        return Ok(None);
    };
    let own = Mailbox::query()
        .filter(Mailbox::in_organization(organization_id) & Mailbox::email.eq(&member.email))
        .get()
        .await?;
    if let Some(mailbox) = own.into_iter().find(Mailbox::is_eligible) {
        return Ok(Some(mailbox));
    }

    let admins = Membership::query()
        .filter(
            Membership::organization_id.eq(organization_id)
                & Membership::role.is_in([Role::OrgAdmin, Role::SuperAdmin]),
        )
        .pluck(Membership::user_id)
        .await?;
    let emails = User::query().filter(User::id.is_in(admins)).pluck(User::email).await?;
    let mailboxes = Mailbox::query()
        .filter(Mailbox::in_organization(organization_id) & Mailbox::email.is_in(emails))
        .get()
        .await?;
    Ok(mailboxes.into_iter().find(Mailbox::is_eligible))
}

/// Creates a one-time set-password link for `member` and emails it from `mailbox`.
/// `compose` gets the link and returns the subject and body.
pub async fn send(
    passwords: &Passwords<User>,
    member: &User,
    mailbox: Mailbox,
    compose: impl FnOnce(&str) -> (String, String) + Send,
) -> laravel::Result<Sent> {
    let reply: Arc<Mutex<Option<String>>> = Arc::default();
    let slot = reply.clone();
    let email = member.email.clone();

    passwords
        .send_reset_link_with(&member.email, async move |user: User, token: String| {
            let url = route!(passwords::show_reset_password, token = &token, email = &email)?;
            let (subject, text) = compose(&url);
            let message = OutgoingEmail {
                to: user.email.clone(),
                subject,
                text,
                ..Default::default()
            };
            let response = mail_provider::send_from(&mailbox, &message)
                .await
                .map_err(|error| laravel::Error::msg(format!("Sending failed: {error}")))?;
            *slot.lock().unwrap_or_else(PoisonError::into_inner) = Some(response);
            Ok(())
        })
        .await?;

    let reply = reply.lock().unwrap_or_else(PoisonError::into_inner).take();
    Ok(reply.map_or(Sent::TooSoon, Sent::Accepted))
}

pub fn reset_body(first_name: &str, url: &str) -> String {
    format!(
        "Hi {first_name},\n\n\
         Someone asked to reset your Techmire Outreach password. Set a new one here. The link works once \
         and expires in 60 minutes:\n\
         {url}\n\n\
         If you didn't ask for this, you can ignore this email; your password hasn't changed.\n\n\
         Techmire Outreach"
    )
}

pub fn first_name(user: &User) -> String {
    user.name.split_whitespace().next().unwrap_or("there").to_owned()
}

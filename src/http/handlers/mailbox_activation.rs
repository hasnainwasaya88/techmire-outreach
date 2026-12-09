use laravel::model::update;
use laravel::prelude::*;

use crate::actions::audit::{self, Entry};
use crate::actions::mailboxes;
use crate::models::{EventLevel, Mailbox, MailboxPolicy, User};

/// Lets campaigns use the mailbox again.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    mut mailbox: Mailbox,
    request: Request,
) -> laravel::Result<Redirect> {
    user.authorize(MailboxPolicy::update, &mailbox).await?;

    update!(mailbox { is_active: true }).await?;
    mailboxes::record_event(
        &mailbox,
        "activated",
        EventLevel::Info,
        format!("Activated by {}.", user.name),
    )
    .await?;
    audit::record(
        &request,
        Entry::new("mailbox.activated", &user).on("mailbox", mailbox.id),
    )
    .await?;

    let status = if mailbox.is_eligible() {
        "Mailbox activated."
    } else {
        "Mailbox activated. Test the connection so campaigns can use it."
    };

    Ok(Redirect::back().with("status", status))
}

/// Stops campaigns from using the mailbox until it's activated again.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    mut mailbox: Mailbox,
    request: Request,
) -> laravel::Result<Redirect> {
    user.authorize(MailboxPolicy::update, &mailbox).await?;

    update!(mailbox { is_active: false }).await?;
    mailboxes::record_event(
        &mailbox,
        "deactivated",
        EventLevel::Info,
        format!("Deactivated by {}.", user.name),
    )
    .await?;
    audit::record(
        &request,
        Entry::new("mailbox.deactivated", &user).on("mailbox", mailbox.id),
    )
    .await?;

    Ok(Redirect::back().with("status", "Mailbox deactivated. Campaigns won't send from it."))
}

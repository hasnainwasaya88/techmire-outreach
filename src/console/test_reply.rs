use laravel::console::{Console, command};

use crate::models::{Mailbox, Message};
use crate::support::mail_provider::{self, OutgoingEmail, inbox};

/// Internal end-to-end check between two of our own mailboxes: confirms a campaign email
/// reached the receiving mailbox's INBOX, then replies to it from that mailbox.
#[command("mailbox:test-reply")]
async fn test_reply(
    /// The outbound message's id (messages.id).
    message: u64,
    /// Only look for the email; don't reply.
    #[arg(long)]
    check_only: bool,
    console: &mut Console,
) -> laravel::Result<()> {
    let original = Message::find_or_fail(message).await?;
    let to = original.to_email.clone().unwrap_or_default();
    let sender = Mailbox::find_or_fail(original.mailbox_id.unwrap_or_default()).await?;

    // Only ever between two mailboxes of the same organisation: never to a prospect.
    let receiver = Mailbox::query()
        .filter(Mailbox::in_organization(original.organization_id) & Mailbox::email.eq(&to))
        .first()
        .await?;
    let Some(receiver) = receiver else {
        console.error(format!("{to} isn't one of the organisation's mailboxes; refusing."));
        return Ok(());
    };

    let message_id = original.message_id.clone().unwrap_or_default();
    let today = laravel::now().in_tz("UTC")?.strftime("%d-%b-%Y").to_string();
    let fetched = inbox::fetch_from(
        &receiver,
        &inbox::Cursor {
            since: today,
            ..Default::default()
        },
        200,
    )
    .await
    .map_err(|error| laravel::Error::msg(error.to_string()))?;
    let landed = fetched
        .messages
        .iter()
        .any(|fetched| String::from_utf8_lossy(&fetched.raw).contains(&message_id));
    console.line(format!(
        "In {}'s INBOX: {}",
        receiver.email,
        if landed { "yes" } else { "not found" }
    ));
    if check_only || !landed {
        return Ok(());
    }

    let subject = original.subject.clone().unwrap_or_default();
    let reply = OutgoingEmail {
        to: sender.email.clone(),
        subject: format!("Re: {subject}"),
        text: "Thanks, this is a test reply from the receiving mailbox.".to_owned(),
        in_reply_to: Some(message_id.clone()),
        references: Some(message_id),
        ..Default::default()
    };
    match mail_provider::send_from(&receiver, &reply).await {
        Ok(response) => console.line(format!(
            "Reply sent from {} to {}: {response}",
            receiver.email, sender.email
        )),
        Err(error) => console.error(format!("Reply failed: {error}")),
    }

    Ok(())
}

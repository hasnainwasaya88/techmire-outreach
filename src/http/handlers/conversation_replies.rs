use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::json;

use crate::actions::audit::{self, Entry};
use crate::actions::{inbox, mailboxes};
use crate::models::{
    Contact, Conversation, ConversationPolicy, Direction, EventLevel, InboxMessage, Mailbox, MessageStatus, User,
};
use crate::support::mail_provider::{self, OutgoingEmail};

#[laravel::input]
#[validate(authorize(ConversationPolicy::reply, route("conversation")))]
pub struct NewReply {
    #[validate(required, max_length(20000))]
    body: String,
}

/// Answers the conversation from the mailbox it came in on, threaded under the last reply.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    mut conversation: Conversation,
    form: ValidRequest<NewReply>,
) -> laravel::Result<Redirect> {
    let Some(mut mailbox) = (match conversation.mailbox_id {
        Some(id) => Mailbox::find(id).await?,
        None => None,
    }) else {
        return Ok(Redirect::back().with(
            "error",
            "This conversation's mailbox was removed, so it can't be answered here.",
        ));
    };

    let last = InboxMessage::query()
        .filter(InboxMessage::conversation_id.eq(conversation.id) & InboxMessage::direction.eq(Direction::Inbound))
        .order_by(InboxMessage::id.desc())
        .first()
        .await?;
    let contact = match conversation.contact_id {
        Some(id) => Contact::find(id).await?,
        None => None,
    };
    let Some(to) = last
        .as_ref()
        .and_then(|message| message.from_email.clone())
        .or_else(|| contact.as_ref().map(|contact| contact.email.clone()))
    else {
        return Ok(Redirect::back().with("error", "There's no address to reply to."));
    };

    let subject = last
        .as_ref()
        .and_then(|message| message.subject.clone())
        .or_else(|| conversation.subject.clone())
        .unwrap_or_default();
    let subject = format!("Re: {}", inbox::strip_reply_prefix(&subject));
    let in_reply_to = last.as_ref().and_then(|message| message.message_id.clone());
    let references = last.as_ref().map(|message| {
        [message.references_header.as_deref(), message.message_id.as_deref()]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" ")
    });
    let domain = mailbox
        .email
        .rsplit_once('@')
        .map_or("localhost", |(_, domain)| domain)
        .to_owned();
    let message_id = format!("{}@{domain}", laravel::str::random(32).to_lowercase());
    let body = form.body.trim().to_owned();

    let email = OutgoingEmail {
        to: to.clone(),
        subject: subject.clone(),
        text: body.clone(),
        message_id: Some(message_id.clone()),
        in_reply_to: in_reply_to.clone(),
        references: references.clone().filter(|refs| !refs.is_empty()),
        ..OutgoingEmail::default()
    };

    match mail_provider::send_from(&mailbox, &email).await {
        Ok(_) => {
            let now = laravel::now().timestamp();
            let sent = create!(InboxMessage {
                organization_id: conversation.organization_id,
                conversation_id: Some(conversation.id),
                campaign_id: conversation.campaign_id,
                contact_id: conversation.contact_id,
                mailbox_id: Some(mailbox.id),
                sent_by: Some(user.id),
                direction: Direction::Outbound,
                message_id: Some(message_id),
                in_reply_to,
                references_header: references,
                from_email: Some(mailbox.email.clone()),
                from_name: mailbox.from_name.clone(),
                to_email: Some(to.clone()),
                subject: Some(subject),
                body: Some(body),
                status: MessageStatus::Sent,
                sent_at: Some(now),
            })
            .await?;

            update!(conversation {
                is_unread: false,
                last_message_at: Some(now),
            })
            .await?;
            mailboxes::record_sent(&mailbox).await?;

            audit::record(
                form.request(),
                Entry::new("inbox.replied", &user)
                    .on("conversation", conversation.id)
                    .changes(json!({ "message_id": sent.id, "to": to, "mailbox": mailbox.email })),
            )
            .await?;

            Ok(Redirect::back().with("status", format!("Reply sent to {to}.")))
        }
        Err(error) if error.is_auth() => {
            mailboxes::pause_for_auth_failure(&mut mailbox, &error.message).await?;
            Ok(Redirect::back().with(
                "error",
                format!("The provider rejected the mailbox's login, so it is paused. Nothing was sent. {error}"),
            ))
        }
        Err(error) => {
            mailboxes::record_event(
                &mailbox,
                "inbox_reply",
                EventLevel::Error,
                format!("Reply to {to} failed: {error}"),
            )
            .await?;
            Ok(Redirect::back().with("error", format!("The reply wasn't sent. {error}")))
        }
    }
}

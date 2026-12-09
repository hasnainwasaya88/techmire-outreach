use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::json;

use crate::actions::audit::{self, Entry};
use crate::actions::inbox;
use crate::models::{
    Contact, Conversation, ConversationPolicy, Direction, InboxCategory, InboxMessage, InboxMessagePolicy, User,
};

#[laravel::input]
#[validate(authorize(InboxMessagePolicy::update, route("inbox_message")))]
pub struct CategoryChange {
    category: InboxCategory,
}

/// A person correcting what the classifier decided an incoming email was.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut inbox_message: InboxMessage,
    form: ValidRequest<CategoryChange>,
) -> laravel::Result<Redirect> {
    let conversation = match inbox_message.conversation_id {
        Some(id) => Conversation::find(id).await?,
        None => None,
    };
    let Some(mut conversation) = conversation.filter(|_| inbox_message.direction == Direction::Inbound) else {
        laravel::abort!(404);
    };
    user.authorize(ConversationPolicy::reply, &conversation).await?;

    let before = inbox_message.category;
    let category = form.category;
    if before == Some(category) {
        return Ok(Redirect::back());
    }

    update!(inbox_message {
        category: Some(category)
    })
    .await?;

    let latest = InboxMessage::query()
        .filter(InboxMessage::conversation_id.eq(conversation.id) & InboxMessage::direction.eq(Direction::Inbound))
        .order_by(InboxMessage::id.desc())
        .first()
        .await?;
    if latest.as_ref().is_some_and(|latest| latest.id == inbox_message.id) {
        update!(conversation {
            category: Some(category)
        })
        .await?;
    }

    if let Some(contact) = match inbox_message.contact_id {
        Some(id) => Contact::find(id).await?,
        None => None,
    } {
        inbox::act_on(&contact, category, &inbox_message, Some(user.id)).await?;
    }

    audit::record(
        form.request(),
        Entry::new("inbox.reclassified", &user)
            .on("message", inbox_message.id)
            .changes(json!({ "from": before, "to": category })),
    )
    .await?;

    let note = match category {
        InboxCategory::Unsubscribe | InboxCategory::Bounce => {
            "Saved. The address is now on the suppression list and its sequences have stopped."
        }
        _ if category.is_human() => "Saved. The contact's sequences have stopped.",
        _ if matches!(before, Some(InboxCategory::Unsubscribe | InboxCategory::Bounce)) => {
            "Saved. The address stays on the suppression list until you remove it there."
        }
        _ => "Saved.",
    };

    Ok(Redirect::back().with("status", note))
}

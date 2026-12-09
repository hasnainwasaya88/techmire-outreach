use std::collections::HashMap;

use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde::Serialize;
use serde_json::{Value, json};

use crate::actions::inbox;
use crate::models::{Contact, Conversation, ConversationPolicy, Direction, InboxCategory, InboxMessage, Mailbox, User};
use crate::support::tenancy;

#[laravel::query]
#[derive(Serialize)]
pub struct InboxFilters {
    #[default]
    #[validate(max_length(255))]
    q: String,
    mailbox: Option<u64>,
    category: Option<InboxCategory>,
    #[default]
    unread: bool,
    #[default = 1]
    #[validate(min_value(1))]
    page: u32,
}

#[laravel::input]
#[validate(authorize(ConversationPolicy::view, route("conversation")))]
pub struct ConversationChange {
    is_unread: bool,
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(filters): Query<InboxFilters>,
) -> laravel::Result<Page> {
    render(&user, filters, None).await
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    Query(filters): Query<InboxFilters>,
    mut conversation: Conversation,
) -> laravel::Result<Page> {
    user.authorize(ConversationPolicy::view, &conversation).await?;

    if conversation.is_unread {
        update!(conversation { is_unread: false }).await?;
    }

    render(&user, filters, Some(conversation)).await
}

pub async fn update(
    mut conversation: Conversation,
    change: ValidRequest<ConversationChange>,
) -> laravel::Result<Redirect> {
    update!(conversation {
        is_unread: change.is_unread
    })
    .await?;

    Ok(if change.is_unread {
        Redirect::to("/inbox").with("status", "Marked as unread.")
    } else {
        Redirect::back()
    })
}

async fn render(user: &User, filters: InboxFilters, selected: Option<Conversation>) -> laravel::Result<Page> {
    let organization_id = tenancy::organization_id(user)?;

    let mut condition = vec![
        Conversation::in_organization(organization_id),
        Conversation::with_replies(),
    ];
    if let Some(mailbox) = filters.mailbox {
        condition.push(Conversation::mailbox_id.eq(mailbox));
    }
    if let Some(category) = filters.category {
        condition.push(Conversation::category.eq(category));
    }
    if filters.unread {
        condition.push(Conversation::is_unread.eq(true));
    }
    let q = filters.q.trim().to_lowercase();
    if !q.is_empty() {
        let contact_ids: Vec<u64> = Contact::query()
            .filter(
                Contact::in_organization(organization_id)
                    & (Contact::email.contains(q.as_str())
                        | Contact::company.contains(q.as_str())
                        | Contact::first_name.contains(q.as_str())
                        | Contact::last_name.contains(q.as_str())),
            )
            .limit(1000)
            .get()
            .await?
            .into_iter()
            .map(|contact| contact.id)
            .collect();
        condition.push(Conversation::contact_id.is_in(contact_ids) | Conversation::subject.contains(q.as_str()));
    }

    let page = Conversation::query()
        .filter(laravel::db::all(condition))
        .order_by(Conversation::last_inbound_at.desc())
        .order_by(Conversation::id.desc())
        .paginate(40)
        .await?
        .appends(&filters);

    let ids: Vec<u64> = page.items().iter().map(|conversation| conversation.id).collect();
    let mut snippets: HashMap<u64, String> = HashMap::new();
    if !ids.is_empty() {
        for message in InboxMessage::query()
            .filter(InboxMessage::conversation_id.is_in(ids) & InboxMessage::direction.eq(Direction::Inbound))
            .order_by(InboxMessage::id.desc())
            .get()
            .await?
        {
            if let Some(conversation_id) = message.conversation_id {
                snippets
                    .entry(conversation_id)
                    .or_insert_with(|| snippet(message.body.as_deref().unwrap_or("")));
            }
        }
    }

    let all_mailboxes = Mailbox::query()
        .filter(Mailbox::in_organization(organization_id))
        .order_by(Mailbox::email.asc())
        .get()
        .await?;
    let mailbox_emails: HashMap<u64, String> = all_mailboxes
        .iter()
        .map(|mailbox| (mailbox.id, mailbox.email.clone()))
        .collect();
    let contact_ids: Vec<u64> = page
        .items()
        .iter()
        .filter_map(|conversation| conversation.contact_id)
        .collect();
    let contacts: HashMap<u64, Contact> = if contact_ids.is_empty() {
        HashMap::new()
    } else {
        Contact::query()
            .filter(Contact::id.is_in(contact_ids))
            .get()
            .await?
            .into_iter()
            .map(|contact| (contact.id, contact))
            .collect()
    };

    let conversations = page.map(|conversation| {
        let snippet = snippets.remove(&conversation.id).unwrap_or_default();
        json!({
            "id": conversation.id,
            "subject": conversation.subject,
            "category": conversation.category,
            "is_unread": conversation.is_unread,
            "last_inbound_at": conversation.last_inbound_at,
            "snippet": snippet,
            "contact": conversation.contact_id.and_then(|id| contacts.get(&id)).map(contact_json),
            "mailbox": conversation.mailbox_id.and_then(|id| mailbox_emails.get(&id)),
        })
    });

    let mailboxes: Vec<Value> = all_mailboxes
        .iter()
        .map(|mailbox| json!({ "id": mailbox.id, "email": mailbox.email }))
        .collect();

    let last_synced_at = crate::models::MailboxSync::query()
        .filter(crate::models::MailboxSync::organization_id.eq(organization_id))
        .get()
        .await?
        .into_iter()
        .filter_map(|state| state.last_synced_at)
        .max();
    let sync_errors: Vec<Value> = crate::models::MailboxSync::query()
        .filter(
            crate::models::MailboxSync::organization_id.eq(organization_id)
                & crate::models::MailboxSync::sync_error.is_not_null(),
        )
        .get()
        .await?
        .into_iter()
        .map(|state| json!({ "email": state.email, "error": state.sync_error }))
        .collect();

    let selected = match selected {
        Some(conversation) => Some(detail(user, conversation).await?),
        None => None,
    };

    Ok(inertia::render(
        "Inbox/Index",
        props! {
            conversations,
            filters,
            mailboxes,
            selected,
            last_synced_at,
            sync_errors,
            categories => InboxCategory::ALL,
        },
    ))
}

fn contact_json(contact: &Contact) -> Value {
    let name = [contact.first_name.as_deref(), contact.last_name.as_deref()]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" ");

    json!({
        "id": contact.id,
        "name": Some(name).filter(|name| !name.trim().is_empty()),
        "email": contact.email,
        "company": contact.company,
        "job_title": contact.job_title,
        "status": contact.status,
    })
}

fn snippet(body: &str) -> String {
    let text = inbox::fresh_text(body).split_whitespace().collect::<Vec<_>>().join(" ");
    match text.char_indices().nth(140) {
        Some((index, _)) => format!("{}…", &text[..index]),
        None => text,
    }
}

async fn detail(user: &User, conversation: Conversation) -> laravel::Result<Value> {
    let contact = match conversation.contact_id {
        Some(id) => Contact::find(id).await?,
        None => None,
    };
    let mailbox = match conversation.mailbox_id {
        Some(id) => Mailbox::find(id).await?,
        None => None,
    };

    let messages: Vec<Value> = InboxMessage::query()
        .filter(InboxMessage::conversation_id.eq(conversation.id))
        .order_by(InboxMessage::id.asc())
        .get()
        .await?
        .into_iter()
        .filter(|message| {
            message.direction == Direction::Inbound
                || matches!(
                    message.status,
                    crate::models::MessageStatus::Sent | crate::models::MessageStatus::Bounced
                )
        })
        .map(|message| {
            let body = message.body.clone().unwrap_or_default();
            let fresh = inbox::fresh_text(&body).to_owned();
            json!({
                "id": message.id,
                "direction": message.direction,
                "from_email": message.from_email,
                "from_name": message.from_name,
                "to_email": message.to_email,
                "subject": message.subject,
                "category": message.category,
                "status": message.status,
                "step": Value::Null,
                "fresh": fresh,
                "has_quote": fresh.len() < body.trim_end().len(),
                "body": body,
                "at": message.sent_at.or(message.received_at).unwrap_or(message.created_at),
            })
        })
        .collect();

    let can_reply = user.can(ConversationPolicy::reply, &conversation).await?;

    Ok(json!({
        "id": conversation.id,
        "subject": conversation.subject,
        "category": conversation.category,
        "is_unread": conversation.is_unread,
        "contact": contact.as_ref().map(contact_json),
        "mailbox": mailbox.map(|mailbox| json!({ "id": mailbox.id, "email": mailbox.email, "from_name": mailbox.from_name })),
        "messages": messages,
        "can_reply": can_reply,
    }))
}

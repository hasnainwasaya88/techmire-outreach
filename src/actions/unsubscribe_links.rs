//! Unsubscribe links in emails that haven't gone out yet. A message's text is rendered when it is
//! queued, link included, so after the app moves to a new address the queued ones still point at
//! the old one. This re-signs them for the current APP_URL.

use laravel::model::update;

use crate::actions::sending;
use crate::models::{Message, MessageStatus};

/// Statuses whose text has not reached anyone yet.
pub const UNSENT: [MessageStatus; 4] = [
    MessageStatus::Scheduled,
    MessageStatus::Held,
    MessageStatus::Queued,
    MessageStatus::Retrying,
];

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Refreshed {
    /// Unsent messages with an unsubscribe token.
    pub checked: usize,
    /// Messages whose link was (or, in a dry run, would be) rewritten.
    pub changed: usize,
}

/// Replaces the signed `/u/{token}` link in `body` with `current`. Returns `None` when the body has
/// no such link or already carries `current`.
pub fn replace_link(body: &str, token: &str, current: &str) -> Option<String> {
    if body.contains(current) {
        return None;
    }
    let marker = format!("/u/{token}");
    let at = body.find(&marker)?;
    let start = body[..at]
        .rfind(|c: char| c.is_whitespace())
        .map_or(0, |index| index + 1);
    let end = body[at..]
        .find(|c: char| c.is_whitespace())
        .map_or(body.len(), |index| at + index);
    Some(format!("{}{}{}", &body[..start], current, &body[end..]))
}

/// Rewrites the unsubscribe link of every unsent message. Running it again changes nothing.
pub async fn refresh(dry_run: bool) -> laravel::Result<Refreshed> {
    let messages = Message::query()
        .filter(Message::status.is_in(UNSENT) & Message::unsubscribe_token.is_not_null())
        .get()
        .await?;

    let mut result = Refreshed::default();
    for mut message in messages {
        let (Some(token), Some(body)) = (message.unsubscribe_token.clone(), message.body.clone()) else {
            continue;
        };
        result.checked += 1;
        let current = sending::unsubscribe_url(&token)?;
        let Some(body) = replace_link(&body, &token, &current) else {
            continue;
        };
        result.changed += 1;
        if !dry_run {
            update!(message { body: Some(body) }).await?;
        }
    }
    Ok(result)
}

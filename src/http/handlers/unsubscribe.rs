//! The signed `/u/{token}` link at the foot of every campaign email, and its one-click
//! `List-Unsubscribe-Post` twin. Public: the signature and the random token stand in for a login.

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::actions::suppression;
use crate::models::{Contact, ContactStatus, Message, SuppressionKind, SuppressionReason};

async fn contact_for(request: &Request, token: &str) -> laravel::Result<(Message, Contact)> {
    laravel::abort_unless(request.has_valid_signature(), 403)?;

    let message = Message::query()
        .filter(Message::unsubscribe_token.eq(token))
        .first()
        .await?;
    let Some(message) = message else { laravel::abort!(404) };
    let Some(contact) = Contact::find(message.contact_id.unwrap_or_default()).await? else {
        laravel::abort!(404)
    };
    Ok((message, contact))
}

/// "a****@school.sch.uk": enough to recognise, not enough to harvest.
fn masked(email: &str) -> String {
    match email.split_once('@') {
        Some((local, domain)) => format!("{}****@{domain}", local.chars().next().unwrap_or('*')),
        None => "****".to_owned(),
    }
}

pub async fn show(Params(token): Params<String>, request: Request) -> laravel::Result<Page> {
    let (_, contact) = contact_for(&request, &token).await?;

    Ok(inertia::render(
        "Unsubscribe",
        props! {
            "email" => masked(&contact.email),
            "done" => contact.status == ContactStatus::Unsubscribed,
        },
    ))
}

pub async fn store(Params(token): Params<String>, request: Request) -> laravel::Result<Redirect> {
    let (message, contact) = contact_for(&request, &token).await?;

    suppression::add(
        message.organization_id,
        SuppressionKind::Email,
        &contact.email,
        SuppressionReason::Unsubscribed,
        Some("Unsubscribed with the link in a campaign email.".to_owned()),
        None,
    )
    .await?;

    Ok(Redirect::back().with("status", "You're unsubscribed. You won't hear from us again."))
}

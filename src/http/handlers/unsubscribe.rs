//! The signed `/u/{token}` link at the foot of every campaign email, and its one-click
//! `List-Unsubscribe-Post` twin. Public: the signature and the random token stand in for a login.

use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::actions::suppression;
use crate::config::services::LegacyUrls;
use crate::models::{Contact, ContactStatus, Message, SuppressionKind, SuppressionReason};
use crate::support::signed_urls;

/// Signed for this address, or for one the app was served at before (`LEGACY_APP_URLS`): links in
/// emails already sent keep the address they were signed for.
fn signed(request: &Request, legacy: &LegacyUrls) -> bool {
    if request.has_valid_signature() {
        return true;
    }
    signed_urls::valid_for_any(&legacy.origins(), request.path(), request.uri().query())
}

async fn contact_for(request: &Request, legacy: &LegacyUrls, token: &str) -> laravel::Result<(Message, Contact)> {
    laravel::abort_unless(signed(request, legacy), 403)?;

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

pub async fn show(
    Params(token): Params<String>,
    legacy: Section<LegacyUrls>,
    request: Request,
) -> laravel::Result<Page> {
    let (_, contact) = contact_for(&request, &legacy, &token).await?;

    Ok(inertia::render(
        "Unsubscribe",
        props! {
            "email" => masked(&contact.email),
            "done" => contact.status == ContactStatus::Unsubscribed,
        },
    ))
}

pub async fn store(
    Params(token): Params<String>,
    legacy: Section<LegacyUrls>,
    request: Request,
) -> laravel::Result<Redirect> {
    let (message, contact) = contact_for(&request, &legacy, &token).await?;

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

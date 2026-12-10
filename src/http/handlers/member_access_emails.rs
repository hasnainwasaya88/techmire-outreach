//! An admin sends a teammate their welcome email: the app's link, their login, and a one-time
//! set-password link. It goes to the teammate's address from their own connected mailbox (or an
//! admin's, if they have none).

use laravel::auth::Passwords;
use laravel::prelude::*;

use crate::actions::audit::{self, Entry};
use crate::actions::password_emails::{self, Sent};
use crate::models::{Membership, OrganizationSettingsPolicy, User};
use crate::support::tenancy;

pub fn body(first_name: &str, email: &str, set_password_url: &str) -> String {
    let app_url = laravel::url::to("/").trim_end_matches('/').to_owned();
    format!(
        "Hi {first_name},\n\n\
         You now have an account on Techmire Outreach, our own platform for the school outreach campaigns.\n\n\
         Link: {app_url}\n\
         (The first time, ngrok shows a warning page: click \"Visit Site\".)\n\
         Your login email: {email}\n\n\
         Set your own password here before you sign in. The link works once and expires in 60 minutes:\n\
         {set_password_url}\n\n\
         What you can do: import contacts, build campaigns, and review and launch the campaigns that send from \
         your mailbox. Please check every campaign carefully before you mark it reviewed, because nothing \
         launches without your review.\n\n\
         The app runs from the office PC, so it's only available while that PC is on.\n\n\
         Thanks,\n\
         Hasnain"
    )
}

pub async fn store(
    Authenticated(admin): Authenticated<User>,
    member: User,
    passwords: Passwords<User>,
    request: Request,
) -> laravel::Result<Redirect> {
    admin.authorize(OrganizationSettingsPolicy::update, ()).await?;
    let organization_id = tenancy::organization_id(&admin)?;
    let in_organization = Membership::query()
        .filter(Membership::organization_id.eq(organization_id) & Membership::user_id.eq(member.id))
        .exists()
        .await?;
    if !in_organization {
        laravel::abort!(404);
    }

    let Some(mailbox) = password_emails::sender_for(&member).await? else {
        return Ok(Redirect::back().with(
            "error",
            format!(
                "Neither {} nor an admin has a connected mailbox to send from.",
                member.email
            ),
        ));
    };

    let first_name = password_emails::first_name(&member);
    let login = member.email.clone();
    let result = password_emails::send(&passwords, &member, mailbox, move |url| {
        (
            "Your access to Techmire Outreach".to_owned(),
            body(&first_name, &login, url),
        )
    })
    .await;

    let status = match &result {
        Ok(Sent::Accepted(reply)) => format!("Access email sent to {}: {reply}", member.email),
        Ok(Sent::TooSoon) => format!(
            "{} was sent a link less than a minute ago; try again shortly.",
            member.email
        ),
        Err(error) => format!("Couldn't send to {}: {error}", member.email),
    };
    audit::record(
        &request,
        Entry::new("member.access_email", &admin)
            .on("user", member.id)
            .changes(serde_json::json!({ "outcome": status })),
    )
    .await?;

    Ok(Redirect::back().with(if result.is_ok() { "status" } else { "error" }, status))
}

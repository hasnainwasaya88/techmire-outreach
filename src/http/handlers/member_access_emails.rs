//! An admin sends a teammate their welcome email: the app's link, their login, and a one-time
//! set-password link. It goes from the teammate's own connected mailbox to that same address.

use std::sync::{Arc, Mutex};

use laravel::auth::Passwords;
use laravel::prelude::*;

use crate::actions::audit::{self, Entry};
use crate::http::handlers::passwords;
use crate::models::{Mailbox, Membership, OrganizationSettingsPolicy, User};
use crate::support::mail_provider::{self, OutgoingEmail};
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

    let mailbox = Mailbox::query()
        .filter(Mailbox::in_organization(organization_id) & Mailbox::email.eq(&member.email))
        .first()
        .await?;
    let Some(mailbox) = mailbox.filter(Mailbox::is_eligible) else {
        return Ok(Redirect::back().with(
            "error",
            format!("{} has no connected mailbox to send from.", member.email),
        ));
    };

    let first_name = member.name.split_whitespace().next().unwrap_or("there").to_owned();
    let response: Arc<Mutex<Option<String>>> = Arc::default();
    let result = {
        let response = response.clone();
        let mailbox = mailbox.clone();
        let email = member.email.clone();
        passwords
            .send_reset_link_with(&member.email, async move |user: User, token: String| {
                let url = route!(passwords::show_reset_password, token = &token, email = &email)?;
                let message = OutgoingEmail {
                    to: user.email.clone(),
                    subject: "Your access to Techmire Outreach".to_owned(),
                    text: body(&first_name, &user.email, &url),
                    ..Default::default()
                };
                let reply = mail_provider::send_from(&mailbox, &message)
                    .await
                    .map_err(|error| laravel::Error::msg(format!("Sending failed: {error}")))?;
                *response.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(reply);
                Ok(())
            })
            .await
    };
    let reply = response.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone();

    let status = match (&result, reply) {
        (Ok(()), Some(reply)) => format!("Access email sent to {}: {reply}", member.email),
        (Ok(()), None) => format!(
            "{} was sent a link less than a minute ago; try again shortly.",
            member.email
        ),
        (Err(error), _) => format!("Couldn't send to {}: {error}", member.email),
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

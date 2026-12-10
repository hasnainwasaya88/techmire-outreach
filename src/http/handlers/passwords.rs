use laravel::auth::Passwords;
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::actions::audit::{self, Entry};
use crate::actions::password_emails;
use crate::http::handlers::auth;
use crate::models::User;
use laravel::validation::ValidRequest;

#[laravel::input]
#[validate(anyone)]
pub struct ForgotPassword {
    #[transform(lowercase)]
    #[validate(required, email)]
    email: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct ResetPassword {
    #[validate(required)]
    token: String,
    #[transform(lowercase)]
    #[validate(required, email)]
    email: String,
    #[validate(required, password, confirmed)]
    password: Password,
}

#[laravel::query]
pub struct ResetLink {
    #[default]
    email: String,
}

pub async fn show_forgot_password() -> Page {
    inertia::render("auth/ForgotPassword", props! {})
}

pub async fn send_reset_link(
    passwords: Passwords<User>,
    Valid(form): Valid<ForgotPassword>,
) -> laravel::Result<Redirect> {
    // MAIL_MAILER is `log`, so the framework's own reset email would only reach the log file
    // (link included). Send it through a connected mailbox instead, or not at all.
    let user = User::query().filter(User::email.eq(&form.email)).first().await?;
    if let Some(user) = user {
        match password_emails::sender_for(&user).await? {
            Some(mailbox) => {
                let first_name = password_emails::first_name(&user);
                let sent = password_emails::send(&passwords, &user, mailbox, move |url| {
                    (
                        "Reset your Techmire Outreach password".to_owned(),
                        password_emails::reset_body(&first_name, url),
                    )
                })
                .await;
                if let Err(error) = sent {
                    tracing::warn!(user_id = user.id, %error, "password reset email failed");
                }
            }
            None => tracing::warn!(user_id = user.id, "no connected mailbox to send a password reset from"),
        }
    }

    Ok(Redirect::back().with("status", "If that email has an account, we've sent it a reset link."))
}

#[laravel::auth::page(reset_password)]
pub async fn show_reset_password(Params(token): Params<String>, Query(ResetLink { email }): Query<ResetLink>) -> Page {
    inertia::render("auth/ResetPassword", props! { "token" => token, "email" => email })
}

pub async fn reset_password(
    passwords: Passwords<User>,
    form: ValidRequest<ResetPassword>,
) -> laravel::Result<Redirect> {
    let user = passwords.reset(&form.email, &form.token, &form.password).await?;
    audit::record(form.request(), Entry::new("auth.password_reset", &user)).await?;

    Ok(redirect!(auth::show_login).with("status", "Your password has been reset."))
}

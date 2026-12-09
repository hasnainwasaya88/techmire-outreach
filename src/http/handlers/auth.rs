use laravel::auth::{Auth, EmailVerification};
use laravel::config::Section;
use laravel::hash::Password;
use laravel::inertia::{self, Inertia, Page, props};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::ValidRequest;

use crate::actions::audit::{self, Entry};
use crate::actions::onboarding::{self, SignUp};
use crate::config::services::Signup;
use crate::http::handlers::dashboard;
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct Login {
    #[transform(lowercase)]
    #[validate(required, email)]
    email: String,
    #[validate(required)]
    password: Password,
    #[serde(default)]
    remember: bool,
}

#[laravel::input]
#[validate(anyone)]
pub struct Register {
    #[validate(required, max_length(255))]
    name: String,
    #[validate(required, max_length(255))]
    organization: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255), unique(User::email))]
    email: String,
    #[validate(required, password, confirmed)]
    password: Password,
}

#[laravel::auth::page(login)]
pub async fn show_login(signup: Section<Signup>) -> Page {
    inertia::render("auth/Login", props! { registration_open => signup.open })
}

pub async fn login(auth: Auth<User>, login: ValidRequest<Login>) -> laravel::Result<Redirect> {
    let limit = Limit::per_minute(5);
    let key = format!("login:{}|{}", login.email, login.request().ip());

    rate_limit::check(&key, limit).await??;

    let user = match auth
        .attempt(&login.email, &login.password)
        .remember(login.remember)
        .await
    {
        Ok(user) => user,
        Err(error) => {
            rate_limit::hit(&key, limit).await?;
            return Err(error);
        }
    };

    rate_limit::clear(&key).await?;

    audit::record(login.request(), Entry::new("auth.login", &user)).await?;

    Ok(Redirect::intended(dashboard::show, ()))
}

pub async fn show_register(signup: Section<Signup>) -> laravel::Result<Page> {
    if !signup.open {
        laravel::abort!(404);
    }

    Ok(inertia::render("auth/Register", props! {}))
}

pub async fn register(
    signup: Section<Signup>,
    auth: Auth<User>,
    verification: EmailVerification<User>,
    form: ValidRequest<Register>,
) -> laravel::Result<Redirect> {
    if !signup.open {
        laravel::abort!(404);
    }

    let user = onboarding::register(SignUp {
        name: &form.name,
        email: &form.email,
        password: &form.password,
        organization: &form.organization,
    })
    .await?;

    auth.login(&user).await?;

    audit::record(form.request(), Entry::new("auth.register", &user)).await?;

    verification.send_link(&user).await?;

    Ok(redirect!(dashboard::show))
}

pub async fn logout(
    Authenticated(user): Authenticated<User>,
    auth: Auth<User>,
    inertia: Inertia,
    request: Request,
) -> laravel::Result<Redirect> {
    audit::record(&request, Entry::new("auth.logout", &user)).await?;

    auth.logout().await?;

    inertia.clear_history();

    Ok(Redirect::to("/login"))
}

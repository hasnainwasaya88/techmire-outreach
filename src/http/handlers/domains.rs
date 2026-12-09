use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};
use serde_json::json;

use crate::actions::audit::{self, Entry};
use crate::actions::domains;
use crate::models::{Domain, DomainPolicy, Mailbox, User};
use crate::support::tenancy;

#[laravel::input]
#[validate(authorize(DomainPolicy::create))]
pub struct NewDomain {
    #[transform(lowercase)]
    #[validate(
        required,
        max_length(253),
        regex(r"\A(?:[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?\.)+[a-z]{2,63}\z")
    )]
    name: String,
    #[transform(lowercase)]
    #[validate(max_length(63), regex(r"\A[a-z0-9][a-z0-9._-]*\z"))]
    dkim_selector: Option<String>,
    #[validate(min_value(1), max_value(100000))]
    daily_limit: Option<i32>,
}

#[laravel::input]
#[validate(authorize(DomainPolicy::update, route("domain")))]
pub struct EditDomain {
    #[transform(lowercase)]
    #[validate(required, max_length(63), regex(r"\A[a-z0-9][a-z0-9._-]*\z"))]
    dkim_selector: String,
    #[validate(required, min_value(1), max_value(100000))]
    daily_limit: i32,
}

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let organization_id = tenancy::organization_id(&user)?;

    let domains = Domain::query()
        .filter(Domain::in_organization(organization_id))
        .order_by(Domain::name.asc())
        .get()
        .await?;

    let can_manage = user.can(DomainPolicy::create, ()).await?;

    Ok(inertia::render(
        "Domains/Index",
        props! { domains, "canManage" => can_manage },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    form: ValidRequest<NewDomain>,
) -> laravel::Result<Redirect> {
    let organization_id = tenancy::organization_id(&user)?;

    let created = create!(Domain {
        organization_id,
        name: &form.name,
        dkim_selector: form
            .dkim_selector
            .clone()
            .filter(|selector| !selector.is_empty())
            .unwrap_or_else(|| "google".to_owned()),
        daily_limit: form.daily_limit.unwrap_or(200),
    })
    .await;

    let domain = match created {
        Ok(domain) => domain,
        Err(error) if db::is_unique_violation(&error) => invalid!(name => "This domain is already registered."),
        Err(error) => return Err(error),
    };

    let linked = domains::attach_mailboxes(&domain).await?;

    audit::record(
        form.request(),
        Entry::new("domain.created", &user)
            .on("domain", domain.id)
            .changes(json!({ "name": domain.name, "dkim_selector": domain.dkim_selector, "daily_limit": domain.daily_limit, "linked_mailboxes": linked })),
    )
    .await?;

    Ok(redirect!(show, &domain).with("status", "Domain added. Run a DNS check to see what to fix."))
}

pub async fn show(Authenticated(user): Authenticated<User>, domain: Domain) -> laravel::Result<Page> {
    user.authorize(DomainPolicy::view, &domain).await?;

    let mailboxes = Mailbox::query()
        .filter(Mailbox::domain_id.eq(domain.id))
        .order_by(Mailbox::email.asc())
        .get()
        .await?;

    let mailbox_limit_total: i64 = mailboxes.iter().map(|mailbox| i64::from(mailbox.daily_limit)).sum();
    let can_manage = user.can(DomainPolicy::update, &domain).await?;

    Ok(inertia::render(
        "Domains/Show",
        props! { domain, mailboxes, "mailboxLimitTotal" => mailbox_limit_total, "canManage" => can_manage },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut domain: Domain,
    form: ValidRequest<EditDomain>,
) -> laravel::Result<Redirect> {
    let before = json!({ "dkim_selector": domain.dkim_selector, "daily_limit": domain.daily_limit });

    update!(domain {
        dkim_selector: &form.dkim_selector,
        daily_limit: form.daily_limit
    })
    .await?;

    audit::record(
        form.request(),
        Entry::new("domain.updated", &user)
            .on("domain", domain.id)
            .changes(json!({
                "before": before,
                "after": { "dkim_selector": domain.dkim_selector, "daily_limit": domain.daily_limit },
            })),
    )
    .await?;

    Ok(redirect!(show, &domain).with("status", "Domain updated."))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    domain: Domain,
    request: Request,
) -> laravel::Result<Redirect> {
    user.authorize(DomainPolicy::delete, &domain).await?;

    let id = domain.id;
    let name = domain.name.clone();

    domain.delete().await?;

    audit::record(
        &request,
        Entry::new("domain.deleted", &user)
            .on("domain", id)
            .changes(json!({ "name": name })),
    )
    .await?;

    Ok(redirect!(index).with("status", "Domain removed."))
}

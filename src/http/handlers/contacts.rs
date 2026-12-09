use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};
use serde_json::json;

use crate::actions::audit::{self, Entry};
use crate::models::{Contact, ContactPolicy, User};
use crate::support::tenancy;

#[laravel::input]
#[validate(authorize(ContactPolicy::create))]
pub struct NewContact {
    #[transform(lowercase)]
    #[validate(required, email, max_length(255))]
    email: String,
    #[validate(max_length(255))]
    first_name: Option<String>,
    #[validate(max_length(255))]
    last_name: Option<String>,
    #[validate(max_length(255))]
    company: Option<String>,
    #[validate(max_length(255))]
    job_title: Option<String>,
}

#[laravel::input]
#[validate(authorize(ContactPolicy::update, route("contact")))]
pub struct EditContact {
    #[validate(max_length(255))]
    first_name: Option<String>,
    #[validate(max_length(255))]
    last_name: Option<String>,
    #[validate(max_length(255))]
    company: Option<String>,
    #[validate(max_length(255))]
    job_title: Option<String>,
}

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let organization_id = tenancy::organization_id(&user)?;

    let contacts = Contact::query()
        .filter(Contact::in_organization(organization_id))
        .order_by(Contact::id.desc())
        .limit(100)
        .get()
        .await?;

    let can_create = user.can(ContactPolicy::create, ()).await?;

    Ok(inertia::render(
        "Contacts/Index",
        props! { contacts, "canCreate" => can_create },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    form: ValidRequest<NewContact>,
) -> laravel::Result<Redirect> {
    let organization_id = tenancy::organization_id(&user)?;

    let created = create!(Contact {
        organization_id,
        email: &form.email,
        first_name: form.first_name.clone(),
        last_name: form.last_name.clone(),
        company: form.company.clone(),
        job_title: form.job_title.clone(),
    })
    .await;

    let contact = match created {
        Ok(contact) => contact,
        Err(error) if db::is_unique_violation(&error) => {
            invalid!(email => "This contact already exists.");
        }
        Err(error) => return Err(error),
    };

    audit::record(
        form.request(),
        Entry::new("contact.created", &user)
            .on("contact", contact.id)
            .changes(json!({ "email": contact.email })),
    )
    .await?;

    Ok(redirect!(index).with("status", "Contact added."))
}

pub async fn show(Authenticated(user): Authenticated<User>, contact: Contact) -> laravel::Result<Page> {
    user.authorize(ContactPolicy::view, &contact).await?;

    Ok(inertia::render("Contacts/Show", props! { contact }))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut contact: Contact,
    form: ValidRequest<EditContact>,
) -> laravel::Result<Redirect> {
    let before = json!({
        "first_name": contact.first_name,
        "last_name": contact.last_name,
        "company": contact.company,
        "job_title": contact.job_title,
    });

    update!(contact {
        first_name: form.first_name.clone(),
        last_name: form.last_name.clone(),
        company: form.company.clone(),
        job_title: form.job_title.clone(),
    })
    .await?;

    audit::record(
        form.request(),
        Entry::new("contact.updated", &user)
            .on("contact", contact.id)
            .changes(json!({
                "before": before,
                "after": {
                    "first_name": contact.first_name,
                    "last_name": contact.last_name,
                    "company": contact.company,
                    "job_title": contact.job_title,
                },
            })),
    )
    .await?;

    Ok(redirect!(show, &contact).with("status", "Contact updated."))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    contact: Contact,
    request: Request,
) -> laravel::Result<Redirect> {
    user.authorize(ContactPolicy::delete, &contact).await?;

    let id = contact.id;
    let email = contact.email.clone();

    contact.delete().await?;

    audit::record(
        &request,
        Entry::new("contact.deleted", &user)
            .on("contact", id)
            .changes(json!({ "email": email })),
    )
    .await?;

    Ok(redirect!(index).with("status", "Contact deleted."))
}

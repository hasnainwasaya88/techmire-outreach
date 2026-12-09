use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};
use serde::Serialize;
use serde_json::json;

use crate::actions::audit::{self, Entry};
use crate::actions::contacts::{self, ContactFilters};
use crate::models::{Contact, ContactList, ContactListPolicy, User};
use crate::support::tenancy;

#[laravel::input]
#[validate(authorize(ContactListPolicy::create))]
pub struct NewList {
    #[validate(required, max_length(255))]
    name: String,
    #[validate(max_length(255))]
    description: Option<String>,
    /// Fill the list with the contacts matching these filters (a saved segment).
    filters: Option<ContactFilters>,
    /// Or with these contacts, ticked on the contacts page.
    #[validate(max_items(10000))]
    contact_ids: Option<Vec<u64>>,
}

#[derive(Serialize)]
struct ListRow {
    #[serde(flatten)]
    list: ContactList,
    contacts_count: u64,
}

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let organization_id = tenancy::organization_id(&user)?;

    let mut lists = Vec::new();
    for list in ContactList::query()
        .filter(ContactList::in_organization(organization_id))
        .order_by(ContactList::name.asc())
        .get()
        .await?
    {
        let contacts_count = list.contacts().count().await?;
        lists.push(ListRow { list, contacts_count });
    }

    let can_create = user.can(ContactListPolicy::create, ()).await?;

    Ok(inertia::render(
        "Lists/Index",
        props! { lists, "canCreate" => can_create },
    ))
}

pub async fn store(Authenticated(user): Authenticated<User>, form: ValidRequest<NewList>) -> laravel::Result<Redirect> {
    let organization_id = tenancy::organization_id(&user)?;

    let created = create!(ContactList {
        organization_id,
        name: form.name.trim(),
        description: form.description.clone().filter(|text| !text.trim().is_empty()),
    })
    .await;

    let list = match created {
        Ok(list) => list,
        Err(error) if db::is_unique_violation(&error) => invalid!(name => "A list with this name already exists."),
        Err(error) => return Err(error),
    };

    let ids = match (&form.contact_ids, &form.filters) {
        (Some(ids), _) => contacts::ids_in_organization(ids, organization_id).await?,
        (None, Some(filters)) => {
            Contact::query()
                .filter(filters.condition(organization_id))
                .pluck(Contact::id)
                .await?
        }
        (None, None) => Vec::new(),
    };
    let added = ids.len();
    contacts::attach_to_list(&ids, list.id).await?;

    audit::record(
        form.request(),
        Entry::new("list.created", &user)
            .on("contact_list", list.id)
            .changes(json!({ "name": list.name, "contacts": added })),
    )
    .await?;

    let message = if form.filters.is_some() || form.contact_ids.is_some() {
        format!("List \"{}\" created with {added} contacts.", list.name)
    } else {
        format!("List \"{}\" created.", list.name)
    };

    Ok(Redirect::back().with("status", message))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    list: ContactList,
    request: Request,
) -> laravel::Result<Redirect> {
    user.authorize(ContactListPolicy::delete, &list).await?;

    let id = list.id;
    let name = list.name.clone();
    list.delete().await?;

    audit::record(
        &request,
        Entry::new("list.deleted", &user)
            .on("contact_list", id)
            .changes(json!({ "name": name })),
    )
    .await?;

    Ok(redirect!(index).with("status", "List deleted. Its contacts were kept."))
}

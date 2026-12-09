use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::json;

use crate::actions::audit::{self, Entry};
use crate::actions::contacts;
use crate::models::{ContactList, ContactListPolicy, User};

#[laravel::input]
#[validate(authorize(ContactListPolicy::update, route("contact_list")))]
pub struct NewMembers {
    #[validate(required, min_items(1), max_items(10000))]
    contact_ids: Vec<u64>,
}

/// Adds the contacts ticked on the contacts page to an existing list.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    list: ContactList,
    form: ValidRequest<NewMembers>,
) -> laravel::Result<Redirect> {
    let ids = contacts::ids_in_organization(&form.contact_ids, list.organization_id).await?;
    contacts::attach_to_list(&ids, list.id).await?;

    audit::record(
        form.request(),
        Entry::new("list.contacts_added", &user)
            .on("contact_list", list.id)
            .changes(json!({ "contacts": ids.len() })),
    )
    .await?;

    Ok(Redirect::back().with("status", format!("Added {} contacts to \"{}\".", ids.len(), list.name)))
}

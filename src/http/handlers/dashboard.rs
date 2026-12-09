use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::models::{Contact, Mailbox, Membership, User};
use crate::support::tenancy;

#[laravel::auth::page(home)]
pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let organization_id = tenancy::organization_id(&user)?;

    let stats = serde_json::json!({
        "contacts": Contact::query().filter(Contact::organization_id.eq(organization_id)).count().await?,
        "mailboxes": Mailbox::query().filter(Mailbox::organization_id.eq(organization_id)).count().await?,
        "members": Membership::query().filter(Membership::organization_id.eq(organization_id)).count().await?,
    });

    Ok(inertia::render("Dashboard", props! { stats }))
}

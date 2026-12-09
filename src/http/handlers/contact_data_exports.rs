use laravel::http::Download;
use laravel::prelude::*;

use crate::actions::audit::{self, Entry};
use crate::actions::privacy;
use crate::models::{Contact, ContactPolicy, User};

/// A subject access request: everything held about this person, as JSON.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    contact: Contact,
    request: Request,
) -> laravel::Result<Download> {
    user.authorize(ContactPolicy::export_data, &contact).await?;

    let data = privacy::export_data(&contact).await?;
    let body = serde_json::to_vec_pretty(&data).map_err(|error| laravel::Error::msg(error.to_string()))?;

    audit::record(
        &request,
        Entry::new("contact.data_exported", &user).on("contact", contact.id),
    )
    .await?;

    Ok(Download::new(format!("contact-{}-data.json", contact.id), body))
}

use laravel::http::Download;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::audit::{self, Entry};
use crate::actions::contacts::ContactFilters;
use crate::models::{Contact, ContactPolicy, User};
use crate::support::tenancy;

const COLUMNS: [&str; 17] = [
    "email",
    "first_name",
    "last_name",
    "company",
    "job_title",
    "phone",
    "website",
    "industry",
    "city",
    "country",
    "status",
    "verification_status",
    "lawful_basis",
    "subscriber_type",
    "source",
    "custom_fields",
    "created_at",
];

/// Downloads the contacts matching the page's filters as CSV.
pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(filters): Query<ContactFilters>,
    request: Request,
) -> laravel::Result<Download> {
    user.authorize(ContactPolicy::export, ()).await?;
    let organization_id = tenancy::organization_id(&user)?;

    let contacts = Contact::query()
        .filter(filters.condition(organization_id))
        .order_by(Contact::id.asc())
        .get()
        .await?;

    let mut writer = csv::Writer::from_writer(Vec::new());
    writer
        .write_record(COLUMNS)
        .map_err(|error| laravel::Error::msg(error.to_string()))?;

    for contact in &contacts {
        let value = serde_json::to_value(contact).map_err(|error| laravel::Error::msg(error.to_string()))?;
        let row = COLUMNS.map(|column| match value.get(column) {
            Some(serde_json::Value::String(text)) => neutralize(text),
            Some(serde_json::Value::Null) | None => String::new(),
            Some(other) => other.to_string(),
        });
        writer
            .write_record(&row)
            .map_err(|error| laravel::Error::msg(error.to_string()))?;
    }

    let bytes = writer
        .into_inner()
        .map_err(|error| laravel::Error::msg(error.to_string()))?;

    audit::record(
        &request,
        Entry::new("contacts.exported", &user).changes(json!({ "count": contacts.len(), "filters": filters })),
    )
    .await?;

    let date = laravel::time::today();
    Ok(Download::new(format!("contacts-{date}.csv"), bytes))
}

/// Stops spreadsheet apps from running a cell that starts like a formula.
pub fn neutralize(text: &str) -> String {
    if text.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{text}")
    } else {
        text.to_owned()
    }
}

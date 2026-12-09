use laravel::http::Download;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::audit::{self, Entry};
use crate::http::handlers::contact_exports::neutralize;
use crate::models::{Suppression, SuppressionPolicy, User};
use crate::support::tenancy;

pub async fn index(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Download> {
    user.authorize(SuppressionPolicy::view_any, ()).await?;
    let organization_id = tenancy::organization_id(&user)?;

    let entries = Suppression::query()
        .filter(Suppression::in_organization(organization_id))
        .order_by(Suppression::id.asc())
        .get()
        .await?;

    let mut writer = csv::Writer::from_writer(Vec::new());
    writer
        .write_record(["value", "kind", "reason", "note", "created_at"])
        .map_err(|error| laravel::Error::msg(error.to_string()))?;

    for entry in &entries {
        let value = serde_json::to_value(entry).map_err(|error| laravel::Error::msg(error.to_string()))?;
        let text = |key: &str| {
            value
                .get(key)
                .and_then(|v| v.as_str())
                .map(neutralize)
                .unwrap_or_default()
        };
        writer
            .write_record([
                text("value"),
                text("kind"),
                text("reason"),
                text("note"),
                text("created_at"),
            ])
            .map_err(|error| laravel::Error::msg(error.to_string()))?;
    }

    let bytes = writer
        .into_inner()
        .map_err(|error| laravel::Error::msg(error.to_string()))?;

    audit::record(
        &request,
        Entry::new("suppressions.exported", &user).changes(json!({ "count": entries.len() })),
    )
    .await?;

    Ok(Download::new(
        format!("suppression-list-{}.csv", laravel::time::today()),
        bytes,
    ))
}

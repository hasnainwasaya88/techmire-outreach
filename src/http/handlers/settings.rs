use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::json;

use crate::actions::audit::{self, Entry};
use crate::models::{Organization, OrganizationSettingsPolicy, User};
use crate::support::tenancy;

#[laravel::input]
#[validate(authorize(OrganizationSettingsPolicy::update))]
pub struct EditSettings {
    #[validate(required, min_value(1), max_value(120))]
    retention_months: i32,
    /// The company name in every campaign email's footer and the default sender name.
    #[validate(max_length(255))]
    sender_name: Option<String>,
    /// Optional; added after the company name in campaign email footers.
    #[validate(max_length(255))]
    postal_address: Option<String>,
    #[validate(required, min_value(1), max_value(10000))]
    daily_send_limit: i32,
}

pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let organization = Organization::find_or_fail(tenancy::organization_id(&user)?).await?;
    let can_update = user.can(OrganizationSettingsPolicy::update, ()).await?;

    Ok(inertia::render(
        "Settings/Show",
        props! { organization, "canUpdate" => can_update },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    form: ValidRequest<EditSettings>,
) -> laravel::Result<Redirect> {
    let mut organization = Organization::find_or_fail(tenancy::organization_id(&user)?).await?;
    let before = organization.retention_months;

    let blank_to_none = |value: &Option<String>| {
        value
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
    };
    update!(organization {
        retention_months: form.retention_months,
        sender_name: blank_to_none(&form.sender_name),
        postal_address: blank_to_none(&form.postal_address),
        daily_send_limit: form.daily_send_limit,
    })
    .await?;

    audit::record(
        form.request(),
        Entry::new("settings.updated", &user)
            .on("organization", organization.id)
            .changes(json!({
                "retention_months": { "before": before, "after": form.retention_months },
                "sender_name": form.sender_name,
                "postal_address": form.postal_address,
                "daily_send_limit": form.daily_send_limit,
            })),
    )
    .await?;

    Ok(redirect!(show).with("status", "Settings saved."))
}

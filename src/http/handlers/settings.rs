use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::json;

use crate::actions::audit::{self, Entry};
use crate::models::{AuditLog, Membership, Organization, OrganizationSettingsPolicy, User};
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
    let members = if can_update {
        team(organization.id).await?
    } else {
        Vec::new()
    };

    Ok(inertia::render(
        "Settings/Show",
        props! { organization, "canUpdate" => can_update, "members" => members },
    ))
}

/// The organisation's people, with when they last signed in and whether they've chosen their
/// own password (signed up, or used a set-password link).
async fn team(organization_id: u64) -> laravel::Result<Vec<serde_json::Value>> {
    let memberships = Membership::query()
        .filter(Membership::organization_id.eq(organization_id))
        .get()
        .await?;
    let users = User::query()
        .filter(
            User::id.is_in(
                memberships
                    .iter()
                    .map(|membership| membership.user_id)
                    .collect::<Vec<_>>(),
            ),
        )
        .order_by(User::name.asc())
        .get()
        .await?;

    let mut members = Vec::with_capacity(users.len());
    for user in users {
        let role = memberships
            .iter()
            .find(|membership| membership.user_id == user.id)
            .map(|membership| membership.role);
        let last_login = AuditLog::query()
            .filter(AuditLog::user_id.eq(user.id) & AuditLog::action.eq("auth.login"))
            .order_by(AuditLog::id.desc())
            .first()
            .await?
            .map(|entry| entry.created_at);
        let password_set = AuditLog::query()
            .filter(AuditLog::user_id.eq(user.id) & AuditLog::action.is_in(["auth.register", "auth.password_reset"]))
            .exists()
            .await?;
        members.push(json!({
            "id": user.id,
            "name": user.name,
            "email": user.email,
            "role": role,
            "last_login": last_login,
            "password_set": password_set,
        }));
    }
    Ok(members)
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

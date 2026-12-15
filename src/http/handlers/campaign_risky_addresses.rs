//! An admin's choice to also email risky (catch-all) addresses from a campaign. Off by default:
//! campaigns email only addresses whose check is valid.

use laravel::model::update;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::audit::{self, Entry};
use crate::models::{Campaign, OrganizationSettingsPolicy, User};
use crate::support::tenancy;

async fn set(user: &User, campaign: &mut Campaign, on: bool, request: &Request) -> laravel::Result<()> {
    user.authorize(OrganizationSettingsPolicy::update, ()).await?;
    if campaign.organization_id != tenancy::organization_id(user)? {
        laravel::abort!(404);
    }
    update!(campaign { include_risky: on }).await?;
    audit::record(
        request,
        Entry::new("campaign.include_risky", user)
            .on("campaign", campaign.id)
            .changes(json!({ "include_risky": on })),
    )
    .await?;
    Ok(())
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    mut campaign: Campaign,
    request: Request,
) -> laravel::Result<Redirect> {
    set(&user, &mut campaign, true, &request).await?;
    Ok(Redirect::back().with("status", "It will also email risky (catch-all) addresses."))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    mut campaign: Campaign,
    request: Request,
) -> laravel::Result<Redirect> {
    set(&user, &mut campaign, false, &request).await?;
    Ok(Redirect::back().with("status", "It emails valid addresses only."))
}

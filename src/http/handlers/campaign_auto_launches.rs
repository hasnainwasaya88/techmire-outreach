//! An admin's standing go-ahead: the campaign launches as soon as its owner marks it reviewed.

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
    update!(campaign {
        launch_when_reviewed: on
    })
    .await?;
    audit::record(
        request,
        Entry::new("campaign.launch_when_reviewed", user)
            .on("campaign", campaign.id)
            .changes(json!({ "launch_when_reviewed": on })),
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
    Ok(Redirect::back().with("status", "It will launch as soon as its owner marks it reviewed."))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    mut campaign: Campaign,
    request: Request,
) -> laravel::Result<Redirect> {
    set(&user, &mut campaign, false, &request).await?;
    Ok(Redirect::back().with("status", "It won't launch on review; someone has to press Launch."))
}

//! The organisation's Emergency stop: nothing sends from any campaign until it's lifted.

use laravel::model::update;
use laravel::prelude::*;

use crate::actions::audit::{self, Entry};
use crate::models::{Organization, OrganizationSettingsPolicy, User};
use crate::support::tenancy;

pub async fn store(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    user.authorize(OrganizationSettingsPolicy::update, ()).await?;
    let mut organization = Organization::find_or_fail(tenancy::organization_id(&user)?).await?;
    update!(organization {
        sending_paused_at: Some(laravel::now().timestamp())
    })
    .await?;
    audit::record(&request, Entry::new("sending.emergency_stop", &user)).await?;
    Ok(Redirect::back().with(
        "status",
        "Emergency stop: no campaign will send until you resume sending.",
    ))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    user.authorize(OrganizationSettingsPolicy::update, ()).await?;
    let mut organization = Organization::find_or_fail(tenancy::organization_id(&user)?).await?;
    update!(organization {
        sending_paused_at: None
    })
    .await?;
    audit::record(&request, Entry::new("sending.resumed", &user)).await?;
    Ok(Redirect::back().with("status", "Sending resumed."))
}

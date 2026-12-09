//! The owner's quality check: "I've read every email and the audience is right."

use laravel::model::update;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::audit::{self, Entry};
use crate::models::{Campaign, CampaignPolicy, User};

pub async fn store(
    Authenticated(user): Authenticated<User>,
    mut campaign: Campaign,
    request: Request,
) -> laravel::Result<Redirect> {
    user.authorize(CampaignPolicy::review, &campaign).await?;

    update!(campaign {
        reviewed_by: Some(user.id),
        reviewed_at: Some(laravel::now().timestamp()),
    })
    .await?;
    audit::record(
        &request,
        Entry::new("campaign.reviewed", &user)
            .on("campaign", campaign.id)
            .changes(json!({ "name": campaign.name })),
    )
    .await?;

    Ok(Redirect::back().with("status", "Marked as reviewed."))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, mut campaign: Campaign) -> laravel::Result<Redirect> {
    user.authorize(CampaignPolicy::review, &campaign).await?;
    update!(campaign {
        reviewed_by: None,
        reviewed_at: None
    })
    .await?;
    Ok(Redirect::back().with("status", "Review withdrawn."))
}

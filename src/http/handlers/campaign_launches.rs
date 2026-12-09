//! Launching, pausing, resuming and stopping a campaign.

use laravel::prelude::*;
use serde_json::json;

use crate::actions::audit::{self, Entry};
use crate::actions::campaigns;
use crate::models::{Campaign, CampaignPolicy, CampaignStatus, User};

/// Launch a draft, or resume a paused campaign. Both pass the checklist first.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    mut campaign: Campaign,
    request: Request,
) -> laravel::Result<Redirect> {
    user.authorize(CampaignPolicy::launch, &campaign).await?;

    let failing: Vec<&str> = campaigns::checklist(&campaign)
        .await?
        .iter()
        .filter(|check| !check.ok)
        .map(|check| check.label)
        .collect();
    if !failing.is_empty() {
        return Ok(Redirect::back().with("status", format!("Not launched. Still to do: {}.", failing.join("; "))));
    }

    let (action, enrolled) = match campaign.status {
        CampaignStatus::Draft => ("campaign.launched", campaigns::launch(&mut campaign).await?),
        CampaignStatus::Paused => ("campaign.resumed", campaigns::resume(&mut campaign).await?),
        _ => return Ok(Redirect::back().with("status", "This campaign can't be launched now.")),
    };

    audit::record(
        &request,
        Entry::new(action, &user)
            .on("campaign", campaign.id)
            .changes(json!({ "enrolled": enrolled })),
    )
    .await?;

    Ok(Redirect::back().with(
        "status",
        format!("Campaign is live. {enrolled} contacts enrolled; sending starts in the next open window."),
    ))
}

/// Pause.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut campaign: Campaign,
    request: Request,
) -> laravel::Result<Redirect> {
    user.authorize(CampaignPolicy::launch, &campaign).await?;
    if campaign.status != CampaignStatus::Active {
        return Ok(Redirect::back().with("status", "Only a live campaign can be paused."));
    }
    campaigns::pause(&mut campaign, &format!("Paused by {}.", user.name)).await?;
    audit::record(
        &request,
        Entry::new("campaign.paused", &user).on("campaign", campaign.id),
    )
    .await?;
    Ok(Redirect::back().with("status", "Paused. Nothing more sends until you resume."))
}

/// Stop for good.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    mut campaign: Campaign,
    request: Request,
) -> laravel::Result<Redirect> {
    user.authorize(CampaignPolicy::launch, &campaign).await?;
    if matches!(campaign.status, CampaignStatus::Stopped | CampaignStatus::Completed) {
        return Ok(Redirect::back());
    }
    campaigns::stop(&mut campaign).await?;
    audit::record(
        &request,
        Entry::new("campaign.stopped", &user).on("campaign", campaign.id),
    )
    .await?;
    Ok(Redirect::back().with("status", "Campaign stopped. Unsent emails were cancelled."))
}

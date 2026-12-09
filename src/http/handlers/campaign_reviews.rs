//! The owner's quality check: "I've read every email and the audience is right."

use laravel::model::update;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::audit::{self, Entry};
use crate::actions::campaigns;
use crate::models::{Campaign, CampaignPolicy, CampaignStatus, User};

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

    if !campaign.launch_when_reviewed || campaign.status != CampaignStatus::Draft {
        return Ok(Redirect::back().with("status", "Marked as reviewed."));
    }

    let failing: Vec<&str> = campaigns::checklist(&campaign)
        .await?
        .iter()
        .filter(|check| !check.ok)
        .map(|check| check.label)
        .collect();
    if !failing.is_empty() {
        return Ok(Redirect::back().with(
            "status",
            format!(
                "Marked as reviewed, but not launched yet. Still to do: {}.",
                failing.join("; ")
            ),
        ));
    }

    let enrolled = campaigns::launch(&mut campaign).await?;
    audit::record(
        &request,
        Entry::new("campaign.launched", &user)
            .on("campaign", campaign.id)
            .changes(json!({ "enrolled": enrolled, "launched_on_review": true })),
    )
    .await?;

    Ok(Redirect::back().with(
        "status",
        format!("Reviewed and live. {enrolled} contacts enrolled; sending starts in the next open window."),
    ))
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

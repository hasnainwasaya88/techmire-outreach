//! Per-contact controls inside a campaign: pause, resume or remove one person.

use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde::{Deserialize, Serialize};

use crate::actions::{campaigns, enrollments};
use crate::models::{Campaign, CampaignPolicy, Enrollment, EnrollmentStatus, User};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Pause,
    Resume,
    Remove,
}

#[laravel::input]
#[validate(authenticated)]
pub struct ChangeEnrollment {
    #[validate(required)]
    action: Action,
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut enrollment: Enrollment,
    form: ValidRequest<ChangeEnrollment>,
) -> laravel::Result<Redirect> {
    let campaign = Campaign::find_or_fail(enrollment.campaign_id).await?;
    user.authorize(CampaignPolicy::launch, &campaign).await?;

    let message = match (form.action, enrollment.status) {
        (Action::Pause, EnrollmentStatus::Active) => {
            update!(enrollment {
                status: EnrollmentStatus::Paused,
                paused_at: Some(laravel::now().timestamp()),
            })
            .await?;
            "Paused for this contact."
        }
        (Action::Resume, EnrollmentStatus::Paused) => {
            let next = campaigns::window(&campaign).next_open(laravel::now().timestamp());
            let next_send_at = enrollment.next_send_at.map(|at| at.max(next));
            update!(enrollment {
                status: EnrollmentStatus::Active,
                paused_at: None,
                next_send_at,
            })
            .await?;
            "Resumed for this contact."
        }
        (Action::Remove, _) => {
            enrollments::end(
                &mut enrollment,
                EnrollmentStatus::Removed,
                &format!("Removed by {}.", user.name),
            )
            .await?;
            "Removed from the campaign; unsent emails cancelled."
        }
        _ => "Nothing to change.",
    };

    Ok(Redirect::back().with("status", message))
}

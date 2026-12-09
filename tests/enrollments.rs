mod common;

use app::actions::enrollments;
use app::models::{Campaign, Contact, Direction, Enrollment, EnrollmentStatus, Message, MessageStatus};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn stopping_a_contact_ends_open_enrollments_and_cancels_unsent_mail(_app: Application) -> laravel::Result<()> {
    let school = common::organization("Techmire").await?;
    let contact = create!(Contact::factory() {
        organization_id: school.id,
        email: "head@oak.sch.uk"
    })
    .await?;
    let campaign = create!(Campaign {
        organization_id: school.id,
        name: "Spring outreach"
    })
    .await?;
    let enrollment = create!(Enrollment {
        organization_id: school.id,
        campaign_id: campaign.id,
        contact_id: contact.id,
    })
    .await?;

    let message = |status: MessageStatus, step: i32| {
        create!(Message {
            organization_id: school.id,
            enrollment_id: Some(enrollment.id),
            contact_id: Some(contact.id),
            campaign_id: Some(campaign.id),
            direction: Direction::Outbound,
            step: Some(step),
            status: status,
        })
    };
    let sent = message(MessageStatus::Sent, 1).await?;
    let queued = message(MessageStatus::Queued, 2).await?;
    let held = message(MessageStatus::Held, 3).await?;

    enrollments::stop_for_contact(contact.id, EnrollmentStatus::Replied, "The contact replied.").await?;

    let enrollment = Enrollment::find_or_fail(enrollment.id).await?;
    assert_eq!(enrollment.status, EnrollmentStatus::Replied);
    assert!(enrollment.ended_at.is_some());
    assert_eq!(Message::find_or_fail(sent.id).await?.status, MessageStatus::Sent);
    assert_eq!(Message::find_or_fail(queued.id).await?.status, MessageStatus::Cancelled);
    assert_eq!(Message::find_or_fail(held.id).await?.status, MessageStatus::Cancelled);

    // Ending again is a no-op.
    enrollments::stop_for_contact(contact.id, EnrollmentStatus::Unsubscribed, "Unsubscribed.").await?;
    assert_eq!(
        Enrollment::find_or_fail(enrollment.id).await?.status,
        EnrollmentStatus::Replied
    );

    Ok(())
}

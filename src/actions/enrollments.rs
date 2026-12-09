//! Ending a contact's place in a campaign, and cancelling what it would still have sent.

use laravel::db::{self, col, values};
use laravel::model::update;

use crate::models::{Enrollment, EnrollmentStatus, MessageStatus};

/// Messages not yet handed to the mail server.
pub const PENDING: [MessageStatus; 4] = [
    MessageStatus::Scheduled,
    MessageStatus::Held,
    MessageStatus::Queued,
    MessageStatus::Retrying,
];

/// Ends an open enrollment and cancels its unsent messages. Does nothing if it already ended.
pub async fn end(enrollment: &mut Enrollment, status: EnrollmentStatus, reason: &str) -> laravel::Result<()> {
    if !EnrollmentStatus::OPEN.contains(&enrollment.status) {
        return Ok(());
    }

    let now = laravel::now().timestamp();
    update!(enrollment {
        status: status,
        ended_reason: Some(reason.to_owned()),
        ended_at: Some(now),
        next_send_at: None,
    })
    .await?;

    cancel_pending(col("enrollment_id").eq(enrollment.id), reason).await
}

/// Called by the inbox when the contact replies: the sequence stops for them.
pub async fn stop_on_reply(enrollment_id: u64) -> laravel::Result<()> {
    if let Some(mut enrollment) = Enrollment::find(enrollment_id).await? {
        end(&mut enrollment, EnrollmentStatus::Replied, "The contact replied.").await?;
    }
    Ok(())
}

/// Ends every open enrollment of a contact (unsubscribe, hard bounce, erasure, suppression).
pub async fn stop_for_contact(contact_id: u64, status: EnrollmentStatus, reason: &str) -> laravel::Result<()> {
    let open = Enrollment::query()
        .filter(Enrollment::contact_id.eq(contact_id) & Enrollment::status.is_in(EnrollmentStatus::OPEN))
        .get()
        .await?;

    for mut enrollment in open {
        end(&mut enrollment, status, reason).await?;
    }

    // Also anything queued for the contact outside an enrollment.
    cancel_pending(col("contact_id").eq(contact_id), reason).await
}

async fn cancel_pending(scope: db::Condition, reason: &str) -> laravel::Result<()> {
    db::table("messages")
        .filter(scope & col("status").is_in(PENDING))
        .update(values! {
            status: MessageStatus::Cancelled,
            last_error: reason.to_owned(),
            updated_at: laravel::now().timestamp(),
        })
        .await?;
    Ok(())
}

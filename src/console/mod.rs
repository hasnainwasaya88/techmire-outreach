mod check_inbox;
mod inspire;

use laravel::schedule::{self, Schedule};

use crate::actions::{inbox, privacy};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("inspire").hourly();
    schedule.call(purge_inactive_contacts).daily_at("03:00");
    schedule
        .call(check_for_replies)
        .name("check-for-replies")
        .every_two_minutes();
}

async fn purge_inactive_contacts() -> laravel::Result<()> {
    privacy::purge_inactive().await?;

    Ok(())
}

async fn check_for_replies() -> laravel::Result<()> {
    inbox::sync_all(None).await?;

    Ok(())
}

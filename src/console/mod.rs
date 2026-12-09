mod inspire;

use laravel::schedule::{self, Schedule};

use crate::actions::privacy;

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("inspire").hourly();
    schedule.call(purge_inactive_contacts).daily_at("03:00");
}

async fn purge_inactive_contacts() -> laravel::Result<()> {
    privacy::purge_inactive().await?;

    Ok(())
}

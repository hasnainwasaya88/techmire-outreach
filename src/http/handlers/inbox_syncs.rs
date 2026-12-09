use laravel::prelude::*;

use crate::actions::inbox;
use crate::models::User;
use crate::support::tenancy;

/// "Check for replies now", instead of waiting for the next scheduled check.
pub async fn store(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    let organization_id = tenancy::organization_id(&user)?;
    let report = inbox::sync_all(Some(organization_id)).await?;

    if let Some(error) = report.error {
        return Ok(Redirect::back().with("error", format!("Couldn't read every mailbox. {error}")));
    }

    Ok(Redirect::back().with(
        "status",
        match report.stored {
            0 => "Checked. No new replies.".to_owned(),
            1 => "Checked. 1 new reply.".to_owned(),
            count => format!("Checked. {count} new replies."),
        },
    ))
}

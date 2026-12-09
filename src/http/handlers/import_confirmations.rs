use laravel::prelude::*;
use laravel::storage;
use serde_json::json;

use crate::actions::audit::{self, Entry};
use crate::actions::imports;
use crate::http::handlers::imports as import_pages;
use crate::models::{Import, ImportPolicy, ImportStatus, User};

/// Runs a previewed import.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    mut import: Import,
    request: Request,
) -> laravel::Result<Redirect> {
    user.authorize(ImportPolicy::update, &import).await?;

    if import.status != ImportStatus::Previewed {
        return Ok(redirect!(import_pages::show, &import).with("error", "Map the columns and check the preview first."));
    }

    let sheet = imports::load_sheet(&import).await?;
    let rows = imports::map_rows(&sheet, &imports::mapping_of(&import));
    let totals = imports::run(&mut import, &rows, Some(user.id)).await?;

    // The contacts are in the database now; don't keep a second copy of the file.
    storage::delete(&import.path).await?;

    audit::record(
        &request,
        Entry::new("import.completed", &user)
            .on("import", import.id)
            .changes(json!(totals)),
    )
    .await?;

    Ok(redirect!(import_pages::show, &import).with(
        "status",
        format!(
            "Import finished: {} added, {} updated, {} skipped, {} suppressed, {} with errors.",
            totals.create, totals.update, totals.skip, totals.suppressed, totals.invalid
        ),
    ))
}

use laravel::http::UploadedFile;
use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};
use serde_json::json;

use crate::actions::audit::{self, Entry};
use crate::actions::suppression;
use crate::models::{SuppressionPolicy, SuppressionReason, User};
use crate::support::{spreadsheet, tenancy};

#[laravel::input]
#[validate(authorize(SuppressionPolicy::create))]
pub struct SuppressionFile {
    #[validate(required, extensions("csv", "txt", "xlsx"), max_kilobytes(5120))]
    file: UploadedFile,
    reason: Option<SuppressionReason>,
}

/// Adds every address or domain in the file's first column (an unsubscribe list from
/// another tool, for example). A header row is skipped automatically.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    form: ValidRequest<SuppressionFile>,
) -> laravel::Result<Redirect> {
    let organization_id = tenancy::organization_id(&user)?;
    let name = form.file.client_name().to_lowercase();
    let extension = name.rsplit_once('.').map(|(_, ext)| ext.to_owned()).unwrap_or_default();

    let bytes = form.file.bytes().await?;
    let sheet = match spreadsheet::parse(&bytes, &extension) {
        Ok(sheet) => sheet,
        Err(message) if message.contains("no contacts") => {
            // One value only: the "header" is the value itself.
            spreadsheet::Sheet {
                headers: Vec::new(),
                rows: vec![vec![String::from_utf8_lossy(&bytes).trim().to_owned()]],
            }
        }
        Err(message) => invalid!(file => message),
    };

    let reason = form.reason.unwrap_or(SuppressionReason::DoNotContact);
    let values = sheet
        .headers
        .iter()
        .take(1)
        .chain(sheet.rows.iter().filter_map(|row| row.first()));

    let (mut added, mut existing, mut rejected, mut contacts_updated) = (0usize, 0usize, 0usize, 0usize);

    for value in values {
        let Some((kind, value)) = suppression::normalize(value) else {
            rejected += 1;
            continue;
        };
        let result = suppression::add(
            organization_id,
            kind,
            &value,
            reason,
            Some("Imported".into()),
            Some(user.id),
        )
        .await?;
        if result.created {
            added += 1
        } else {
            existing += 1
        }
        contacts_updated += result.contacts_updated;
    }

    // The first "rejected" value is usually just the header row.
    let rejected = rejected.saturating_sub(usize::from(
        sheet
            .headers
            .first()
            .is_some_and(|h| suppression::normalize(h).is_none()),
    ));

    audit::record(
        form.request(),
        Entry::new("suppressions.imported", &user).changes(json!({
            "added": added, "already_listed": existing, "rejected": rejected, "contacts_updated": contacts_updated,
        })),
    )
    .await?;

    Ok(Redirect::back().with(
        "status",
        format!("{added} added, {existing} already listed, {rejected} not recognised; {contacts_updated} contacts set to do not contact."),
    ))
}

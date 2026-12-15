//! Upload of an outside email checker's results file, applied to existing contacts.

use laravel::http::UploadedFile;
use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};
use serde_json::json;

use crate::actions::audit::{self, Entry};
use crate::actions::verification_imports;
use crate::models::{ContactPolicy, User};
use crate::support::{spreadsheet, tenancy};

#[laravel::input]
#[validate(authorize(ContactPolicy::create))]
pub struct VerificationResults {
    #[validate(required, extensions("csv", "txt", "xlsx"), max_kilobytes(20480))]
    file: UploadedFile,
    /// The checker's name, saved with each verdict. Defaults to "Email Awesome".
    #[validate(max_length(60))]
    source: Option<String>,
    /// Header of the email column, when it isn't found automatically.
    #[validate(max_length(100))]
    email_column: Option<String>,
    /// Header of the result column, when it isn't found automatically.
    #[validate(max_length(100))]
    result_column: Option<String>,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    form: ValidRequest<VerificationResults>,
) -> laravel::Result<Redirect> {
    let organization_id = tenancy::organization_id(&user)?;
    let name = form.file.client_name().to_lowercase();
    let extension = name.rsplit_once('.').map(|(_, ext)| ext.to_owned()).unwrap_or_default();
    let bytes = form.file.bytes().await?;
    let sheet = match spreadsheet::parse(&bytes, &extension) {
        Ok(sheet) => sheet,
        Err(message) => invalid!(file => message),
    };

    let columns = sheet.headers.join(", ");
    let Some(email) = verification_imports::email_column(&sheet.headers, form.email_column.as_deref()) else {
        invalid!(email_column => format!("Couldn't find the email column. Type its header; the file has: {columns}."))
    };
    let Some(result) = verification_imports::result_column(&sheet.headers, form.result_column.as_deref()) else {
        invalid!(result_column => format!("Couldn't find the result column. Type its header; the file has: {columns}."))
    };

    let source = form
        .source
        .as_deref()
        .map(str::trim)
        .filter(|source| !source.is_empty())
        .unwrap_or("Email Awesome");
    let date = laravel::now().in_tz("Europe/London")?.strftime("%-d %b").to_string();
    let label = format!("{source}, {date}");

    let summary = verification_imports::apply(organization_id, &sheet, email, result, &label).await?;

    audit::record(
        form.request(),
        Entry::new("contacts.verification_imported", &user).changes(json!({
            "source": label,
            "file": form.file.client_name(),
            "email_column": sheet.headers[email],
            "result_column": sheet.headers[result],
            "summary": summary,
        })),
    )
    .await?;

    let mut message = format!(
        "{label}: {} rows, {} matched contacts: {} valid, {} invalid, {} risky. {} not in your contacts (nothing created).",
        summary.rows, summary.matched, summary.valid, summary.invalid, summary.risky, summary.not_found
    );
    if summary.unrecognised > 0 {
        message.push_str(&format!(
            " {} rows had a result we don't recognise and were skipped.",
            summary.unrecognised
        ));
    }
    message.push_str(" Campaigns email valid addresses only.");
    Ok(Redirect::back().with("status", message))
}

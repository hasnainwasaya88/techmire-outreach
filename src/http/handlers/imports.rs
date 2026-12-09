use laravel::http::UploadedFile;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};
use serde_json::json;

use crate::actions::audit::{self, Entry};
use crate::actions::contacts;
use crate::actions::imports::{self, FIELDS};
use crate::models::{ContactList, Duplicates, Import, ImportPolicy, ImportStatus, LawfulBasis, SubscriberType, User};
use crate::support::{spreadsheet, tenancy};

#[laravel::input]
#[validate(authorize(ImportPolicy::create))]
pub struct NewImport {
    #[validate(required, extensions("csv", "txt", "xlsx", "xls"), max_kilobytes(10240))]
    file: UploadedFile,
    /// Where the data came from, e.g. "GIAS export Dec 2026" (kept on every contact).
    #[validate(required, max_length(255))]
    source: String,
    #[validate(required)]
    lawful_basis: LawfulBasis,
    #[validate(required)]
    subscriber_type: SubscriberType,
    duplicates: Option<Duplicates>,
    contact_list_id: Option<u64>,
    #[validate(max_length(255))]
    new_list: Option<String>,
    #[validate(max_length(1000))]
    tags: Option<String>,
}

#[laravel::input]
#[validate(authorize(ImportPolicy::update, route("import")))]
pub struct ImportMapping {
    mapping: Vec<String>,
}

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let organization_id = tenancy::organization_id(&user)?;

    let imports = Import::query()
        .filter(Import::organization_id.eq(organization_id))
        .order_by(Import::id.desc())
        .limit(50)
        .get()
        .await?;

    let can_create = user.can(ImportPolicy::create, ()).await?;

    Ok(inertia::render(
        "Imports/Index",
        props! { imports, "canCreate" => can_create },
    ))
}

pub async fn create(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(ImportPolicy::create, ()).await?;
    let organization_id = tenancy::organization_id(&user)?;

    let lists = ContactList::query()
        .filter(ContactList::in_organization(organization_id))
        .order_by(ContactList::name.asc())
        .get()
        .await?;

    Ok(inertia::render("Imports/Create", props! { lists }))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    form: ValidRequest<NewImport>,
) -> laravel::Result<Redirect> {
    let organization_id = tenancy::organization_id(&user)?;

    let file_name: String = form.file.client_name().chars().take(200).collect();
    let extension = file_name
        .rsplit_once('.')
        .map(|(_, ext)| ext.to_lowercase())
        .unwrap_or_default();

    let bytes = form.file.bytes().await?;
    let sheet = match spreadsheet::parse(&bytes, &extension) {
        Ok(sheet) => sheet,
        Err(message) => invalid!(file => message),
    };

    let contact_list_id = match (form.contact_list_id, form.new_list.as_deref().map(str::trim)) {
        (_, Some(name)) if !name.is_empty() => Some(find_or_create_list(organization_id, name).await?),
        (Some(id), _) => {
            let list = ContactList::find(id)
                .await?
                .filter(|list| list.organization_id == organization_id);
            match list {
                Some(list) => Some(list.id),
                None => invalid!(contact_list_id => "Choose one of your lists."),
            }
        }
        _ => None,
    };

    let path = form.file.store("imports").await?;
    let tags = form.tags.as_deref().map(contacts::split_tags).unwrap_or_default();

    let import = create!(Import {
        organization_id,
        user_id: Some(user.id),
        contact_list_id,
        file_name: &file_name,
        path,
        source: form.source.trim(),
        lawful_basis: form.lawful_basis,
        subscriber_type: form.subscriber_type,
        duplicates: form.duplicates.unwrap_or_default(),
        tags: Some(json!(tags)),
        headers: Some(json!(sheet.headers)),
        mapping: Some(json!(imports::guess_mapping(&sheet.headers))),
        total_rows: i32::try_from(sheet.rows.len()).unwrap_or(i32::MAX),
    })
    .await?;

    audit::record(
        form.request(),
        Entry::new("import.uploaded", &user)
            .on("import", import.id)
            .changes(json!({ "file": file_name, "rows": sheet.rows.len(), "source": import.source })),
    )
    .await?;

    Ok(redirect!(show, &import))
}

async fn find_or_create_list(organization_id: u64, name: &str) -> laravel::Result<u64> {
    if let Some(list) = ContactList::query()
        .filter(ContactList::in_organization(organization_id) & ContactList::name.eq(name))
        .first()
        .await?
    {
        return Ok(list.id);
    }

    Ok(create!(ContactList { organization_id, name }).await?.id)
}

pub async fn show(Authenticated(user): Authenticated<User>, import: Import) -> laravel::Result<Page> {
    user.authorize(ImportPolicy::update, &import).await?;

    let mapping = imports::mapping_of(&import);
    let headers: Vec<String> = import
        .headers
        .as_ref()
        .and_then(|headers| serde_json::from_value(headers.clone()).ok())
        .unwrap_or_default();

    // A completed import's file is deleted, so there's nothing left to sample.
    let (sample, preview) = if import.status == ImportStatus::Completed {
        (Vec::new(), None)
    } else {
        let sheet = imports::load_sheet(&import).await?;
        let sample: Vec<Vec<String>> = sheet.rows.iter().take(5).cloned().collect();
        let preview = if import.status == ImportStatus::Previewed {
            let rows = imports::map_rows(&sheet, &mapping);
            Some(imports::preview(&import, &rows).await?)
        } else {
            None
        };
        (sample, preview)
    };

    let list = match import.contact_list_id {
        Some(id) => ContactList::find(id).await?,
        None => None,
    };
    let fields: Vec<_> = FIELDS
        .iter()
        .map(|(key, label)| json!({ "key": key, "label": label }))
        .collect();

    Ok(inertia::render(
        "Imports/Show",
        props! { import, mapping, sample, preview, fields, list, headers },
    ))
}

/// Saves the column mapping and validates every row, moving the import to its preview.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut import: Import,
    form: ValidRequest<ImportMapping>,
) -> laravel::Result<Redirect> {
    if import.status == ImportStatus::Completed {
        invalid!(mapping => "This import has already run.");
    }

    let sheet = imports::load_sheet(&import).await?;

    if let Err(message) = imports::validate_mapping(&sheet.headers, &form.mapping) {
        invalid!(mapping => message);
    }

    let rows = imports::map_rows(&sheet, &form.mapping);
    let invalid_rows = rows.iter().filter(|row| !row.is_valid()).count();
    let to_count = |n: usize| i32::try_from(n).unwrap_or(i32::MAX);

    update!(import {
        mapping: Some(json!(form.mapping)),
        status: ImportStatus::Previewed,
        total_rows: to_count(rows.len()),
        valid_rows: to_count(rows.len() - invalid_rows),
        invalid_rows: to_count(invalid_rows),
    })
    .await?;

    audit::record(
        form.request(),
        Entry::new("import.mapped", &user)
            .on("import", import.id)
            .changes(json!({ "mapping": form.mapping })),
    )
    .await?;

    Ok(redirect!(show, &import))
}

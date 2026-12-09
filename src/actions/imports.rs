use std::collections::{BTreeMap, HashMap, HashSet};

use laravel::db;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::storage;
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::actions::contacts::{self, TagCache};
use crate::actions::suppression::SuppressedSet;
use crate::models::{Contact, Duplicates, Import, ImportStatus};
use crate::support::spreadsheet::{self, Sheet};
use crate::support::verification;

/// Contact fields a column can be mapped to. `custom` keeps the column as a custom field
/// named after its header; an empty key leaves the column out.
pub const FIELDS: [(&str, &str); 13] = [
    ("email", "Email"),
    ("first_name", "First name"),
    ("last_name", "Last name"),
    ("company", "Organisation / school"),
    ("job_title", "Job title"),
    ("phone", "Phone"),
    ("website", "Website"),
    ("industry", "Industry / sector"),
    ("city", "Town / city"),
    ("country", "Country"),
    ("tags", "Tags (comma separated)"),
    ("custom", "Custom field"),
    ("", "Don't import"),
];

const SINGLE_FIELDS: [&str; 10] = [
    "email",
    "first_name",
    "last_name",
    "company",
    "job_title",
    "phone",
    "website",
    "industry",
    "city",
    "country",
];

pub fn guess_field(header: &str) -> &'static str {
    let key: String = header
        .to_lowercase()
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect();

    match key.as_str() {
        "email" | "emailaddress" | "mail" | "workemail" | "businessemail" | "contactemail" => "email",
        "firstname" | "forename" | "givenname" | "first" => "first_name",
        "lastname" | "surname" | "familyname" | "last" => "last_name",
        "company" | "organisation" | "organization" | "school" | "schoolname" | "institution" | "establishment"
        | "establishmentname" | "college" | "trust" | "account" => "company",
        "jobtitle" | "title" | "position" | "role" => "job_title",
        "phone" | "telephone" | "tel" | "phonenumber" | "mobile" => "phone",
        "website" | "url" | "web" | "site" | "schoolwebsite" => "website",
        "industry" | "sector" | "phase" | "phaseofeducation" | "type" | "typeofestablishment" => "industry",
        "city" | "town" | "locality" => "city",
        "country" => "country",
        "tags" | "tag" | "labels" => "tags",
        _ => "custom",
    }
}

pub fn guess_mapping(headers: &[String]) -> Vec<String> {
    let mut taken = HashSet::new();

    headers
        .iter()
        .map(|header| {
            let field = guess_field(header);
            if SINGLE_FIELDS.contains(&field) && !taken.insert(field) {
                "custom".to_owned()
            } else {
                field.to_owned()
            }
        })
        .collect()
}

pub fn custom_key(header: &str) -> String {
    let mut key = String::new();

    for c in header.trim().to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            key.push(c);
        } else if !key.ends_with('_') && !key.is_empty() {
            key.push('_');
        }
    }

    let key = key.trim_end_matches('_').chars().take(64).collect::<String>();
    if key.is_empty() { "field".to_owned() } else { key }
}

pub fn validate_mapping(headers: &[String], mapping: &[String]) -> Result<(), String> {
    if mapping.len() != headers.len() {
        return Err("Choose a field for every column.".into());
    }

    if let Some(unknown) = mapping.iter().find(|field| !FIELDS.iter().any(|(key, _)| key == field)) {
        return Err(format!("\"{unknown}\" isn't a contact field."));
    }

    for field in SINGLE_FIELDS {
        let count = mapping.iter().filter(|mapped| *mapped == field).count();
        let label = FIELDS
            .iter()
            .find(|(key, _)| *key == field)
            .map_or(field, |(_, label)| label);

        if field == "email" && count == 0 {
            return Err("Choose which column holds the email address.".into());
        }
        if count > 1 {
            return Err(format!("{label} is chosen for more than one column."));
        }
    }

    Ok(())
}

#[derive(Debug, Default, Clone)]
pub struct MappedRow {
    /// The row's line in the file, counting the header as line 1.
    pub line: usize,
    pub email: String,
    pub fields: BTreeMap<&'static str, String>,
    pub custom: Map<String, Value>,
    pub tags: Vec<String>,
    pub errors: Vec<String>,
}

impl MappedRow {
    pub fn field(&self, name: &str) -> Option<String> {
        self.fields.get(name).cloned()
    }

    pub fn is_valid(&self) -> bool {
        self.errors.is_empty()
    }
}

/// Applies the column mapping to every row and validates each one. A repeated address is
/// an error on its later rows, so each person is imported once.
pub fn map_rows(sheet: &Sheet, mapping: &[String]) -> Vec<MappedRow> {
    let mut first_line_of: HashMap<String, usize> = HashMap::new();

    sheet
        .rows
        .iter()
        .enumerate()
        .map(|(index, cells)| {
            let mut row = MappedRow {
                line: index + 2,
                ..MappedRow::default()
            };

            for (column, field) in mapping.iter().enumerate() {
                let value = cells.get(column).map(|cell| cell.trim()).unwrap_or_default();

                if value.is_empty() || field.is_empty() {
                    continue;
                }

                match field.as_str() {
                    "email" => row.email = value.trim_matches(['<', '>']).to_lowercase(),
                    "tags" => row.tags.extend(contacts::split_tags(value)),
                    "custom" => {
                        let header = sheet.headers.get(column).map_or("field", String::as_str);
                        row.custom
                            .insert(custom_key(header), Value::String(truncate(value, 1_000)));
                    }
                    other => {
                        let Some(key) = SINGLE_FIELDS.iter().find(|key| **key == other) else {
                            continue;
                        };
                        if value.chars().count() > 255 {
                            row.errors.push(format!("{other} is longer than 255 characters."));
                        }
                        row.fields.insert(key, truncate(value, 255));
                    }
                }
            }

            if row.email.is_empty() {
                row.errors.push("Email is missing.".into());
            } else if let Err(reason) = verification::check_syntax(&row.email) {
                row.errors.push(format!("Email isn't valid: {reason}"));
            } else if let Some(first) = first_line_of.get(&row.email) {
                row.errors.push(format!("Same email as line {first}."));
            } else {
                first_line_of.insert(row.email.clone(), row.line);
            }

            row
        })
        .collect()
}

fn truncate(value: &str, max: usize) -> String {
    value.chars().take(max).collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RowOutcome {
    Error,
    Create,
    Update,
    Skip,
    Suppressed,
}

#[derive(Debug, Serialize)]
pub struct PreviewRow {
    pub line: usize,
    pub email: String,
    pub name: String,
    pub company: String,
    pub outcome: RowOutcome,
    pub errors: Vec<String>,
}

#[derive(Debug, Default, Serialize)]
pub struct Totals {
    pub total: usize,
    pub invalid: usize,
    pub create: usize,
    pub update: usize,
    pub skip: usize,
    pub suppressed: usize,
}

#[derive(Debug, Serialize)]
pub struct Preview {
    pub totals: Totals,
    pub rows: Vec<PreviewRow>,
}

pub async fn load_sheet(import: &Import) -> laravel::Result<Sheet> {
    let bytes = storage::get(&import.path).await?;
    let extension = import
        .file_name
        .rsplit_once('.')
        .map(|(_, ext)| ext.to_lowercase())
        .unwrap_or_default();

    spreadsheet::parse(&bytes, &extension).map_err(laravel::Error::msg)
}

pub fn mapping_of(import: &Import) -> Vec<String> {
    import
        .mapping
        .as_ref()
        .and_then(|mapping| serde_json::from_value(mapping.clone()).ok())
        .unwrap_or_default()
}

pub fn tags_of(import: &Import) -> Vec<String> {
    import
        .tags
        .as_ref()
        .and_then(|tags| serde_json::from_value(tags.clone()).ok())
        .unwrap_or_default()
}

async fn existing_contacts(organization_id: u64, emails: Vec<String>) -> laravel::Result<HashMap<String, Contact>> {
    let mut existing = HashMap::new();

    for chunk in emails.chunks(1_000) {
        for contact in Contact::query()
            .filter(Contact::in_organization(organization_id) & Contact::email.is_in(chunk.to_vec()))
            .get()
            .await?
        {
            existing.insert(contact.email.clone(), contact);
        }
    }

    Ok(existing)
}

fn outcome(
    row: &MappedRow,
    existing: &HashMap<String, Contact>,
    suppressed: &SuppressedSet,
    duplicates: Duplicates,
) -> RowOutcome {
    if !row.is_valid() {
        RowOutcome::Error
    } else if suppressed.contains(&row.email) {
        RowOutcome::Suppressed
    } else if existing.contains_key(&row.email) {
        match duplicates {
            Duplicates::Update => RowOutcome::Update,
            Duplicates::Skip => RowOutcome::Skip,
        }
    } else {
        RowOutcome::Create
    }
}

/// Works out what confirming would do to each row, without writing anything.
pub async fn preview(import: &Import, rows: &[MappedRow]) -> laravel::Result<Preview> {
    let emails = rows
        .iter()
        .filter(|row| row.is_valid())
        .map(|row| row.email.clone())
        .collect();
    let existing = existing_contacts(import.organization_id, emails).await?;
    let suppressed = SuppressedSet::load(import.organization_id).await?;

    let mut totals = Totals {
        total: rows.len(),
        ..Totals::default()
    };
    let mut shown = Vec::new();

    for row in rows {
        let outcome = outcome(row, &existing, &suppressed, import.duplicates);

        match outcome {
            RowOutcome::Error => totals.invalid += 1,
            RowOutcome::Create => totals.create += 1,
            RowOutcome::Update => totals.update += 1,
            RowOutcome::Skip => totals.skip += 1,
            RowOutcome::Suppressed => totals.suppressed += 1,
        }

        let show = shown.len() < 100 || (outcome == RowOutcome::Error && shown.len() < 300);
        if show {
            let name = [row.field("first_name"), row.field("last_name")]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" ");

            shown.push(PreviewRow {
                line: row.line,
                email: row.email.clone(),
                name,
                company: row.field("company").unwrap_or_default(),
                outcome,
                errors: row.errors.clone(),
            });
        }
    }

    Ok(Preview { totals, rows: shown })
}

fn merge_custom(existing: Option<&Value>, incoming: &Map<String, Value>) -> Option<Value> {
    let mut merged = existing.and_then(Value::as_object).cloned().unwrap_or_default();
    merged.extend(incoming.clone());

    (!merged.is_empty()).then_some(Value::Object(merged))
}

/// Imports every valid row: creates new contacts, updates or skips existing ones, never
/// touches suppressed addresses, then adds the contacts to the import's list and tags.
pub async fn run(import: &mut Import, rows: &[MappedRow], user_id: Option<u64>) -> laravel::Result<Totals> {
    let organization_id = import.organization_id;
    let emails = rows
        .iter()
        .filter(|row| row.is_valid())
        .map(|row| row.email.clone())
        .collect();
    let mut existing = existing_contacts(organization_id, emails).await?;
    let suppressed = SuppressedSet::load(organization_id).await?;
    let mut tags = TagCache::load(organization_id).await?;
    let import_tag_ids = tags.ids(&tags_of(import)).await?;

    let mut totals = Totals {
        total: rows.len(),
        ..Totals::default()
    };
    let mut imported_ids = Vec::new();
    let mut row_tags: HashMap<Vec<String>, Vec<u64>> = HashMap::new();
    let now = laravel::now().timestamp();

    for row in rows {
        let contact = match outcome(row, &existing, &suppressed, import.duplicates) {
            RowOutcome::Error => {
                totals.invalid += 1;
                continue;
            }
            RowOutcome::Suppressed => {
                totals.suppressed += 1;
                continue;
            }
            RowOutcome::Skip => {
                totals.skip += 1;
                existing.get(&row.email).cloned()
            }
            RowOutcome::Update => {
                let mut contact = existing.get(&row.email).cloned().or_abort(500)?;
                let keep = |field: &str, current: &Option<String>| row.field(field).or_else(|| current.clone());

                update!(contact {
                    first_name: keep("first_name", &contact.first_name),
                    last_name: keep("last_name", &contact.last_name),
                    company: keep("company", &contact.company),
                    job_title: keep("job_title", &contact.job_title),
                    phone: keep("phone", &contact.phone),
                    website: keep("website", &contact.website),
                    industry: keep("industry", &contact.industry),
                    city: keep("city", &contact.city),
                    country: keep("country", &contact.country),
                    custom_fields: merge_custom(contact.custom_fields.as_ref(), &row.custom),
                    last_activity_at: Some(now),
                })
                .await?;

                contacts::log_activity(
                    &contact,
                    user_id,
                    "imported",
                    format!("Updated by import of {}.", import.file_name),
                    Some(json!({ "import_id": import.id, "line": row.line })),
                )
                .await?;

                totals.update += 1;
                Some(contact)
            }
            RowOutcome::Create => {
                let created = create!(Contact {
                    organization_id,
                    email: &row.email,
                    first_name: row.field("first_name"),
                    last_name: row.field("last_name"),
                    company: row.field("company"),
                    job_title: row.field("job_title"),
                    phone: row.field("phone"),
                    website: row.field("website"),
                    industry: row.field("industry"),
                    city: row.field("city"),
                    country: row.field("country"),
                    source: Some(import.source.clone()),
                    lawful_basis: import.lawful_basis,
                    subscriber_type: import.subscriber_type,
                    custom_fields: merge_custom(None, &row.custom),
                    import_id: Some(import.id),
                    last_activity_at: Some(now),
                })
                .await;

                match created {
                    Ok(contact) => {
                        contacts::log_activity(
                            &contact,
                            user_id,
                            "imported",
                            format!("Imported from {} (source: {}).", import.file_name, import.source),
                            Some(json!({ "import_id": import.id, "line": row.line })),
                        )
                        .await?;
                        totals.create += 1;
                        existing.insert(contact.email.clone(), contact.clone());
                        Some(contact)
                    }
                    // Added by someone else while this import ran: leave it as it is.
                    Err(error) if db::is_unique_violation(&error) => {
                        totals.skip += 1;
                        None
                    }
                    Err(error) => return Err(error),
                }
            }
        };

        let Some(contact) = contact else { continue };
        imported_ids.push(contact.id);

        if !row.tags.is_empty() {
            let ids = match row_tags.get(&row.tags) {
                Some(ids) => ids.clone(),
                None => {
                    let ids = tags.ids(&row.tags).await?;
                    row_tags.insert(row.tags.clone(), ids.clone());
                    ids
                }
            };
            contacts::attach_tags(&[contact.id], &ids).await?;
        }
    }

    if !import_tag_ids.is_empty() {
        contacts::attach_tags(&imported_ids, &import_tag_ids).await?;
    }
    if let Some(list_id) = import.contact_list_id {
        contacts::attach_to_list(&imported_ids, list_id).await?;
    }

    let to_count = |n: usize| i32::try_from(n).unwrap_or(i32::MAX);

    update!(import {
        status: ImportStatus::Completed,
        total_rows: to_count(totals.total),
        valid_rows: to_count(totals.total - totals.invalid),
        invalid_rows: to_count(totals.invalid),
        created_count: to_count(totals.create),
        updated_count: to_count(totals.update),
        skipped_count: to_count(totals.skip),
        suppressed_count: to_count(totals.suppressed),
        completed_at: Some(now),
    })
    .await?;

    Ok(totals)
}

use std::collections::HashMap;

use laravel::db::{self, Condition, col, values};
use laravel::model::{create, update};
use serde::Serialize;
use serde_json::Value;

use crate::models::{Contact, ContactActivity, ContactStatus, Tag, VerificationStatus};

/// The filters on the contacts page, also used to export or save the same contacts as a list.
#[laravel::query]
#[derive(Clone, Debug, Default, Serialize)]
pub struct ContactFilters {
    #[default]
    #[validate(max_length(100))]
    pub q: String,
    pub status: Option<ContactStatus>,
    pub verification: Option<VerificationStatus>,
    /// A tag's id, or its name (so links like `?tag=hassan` work).
    #[validate(max_length(100))]
    pub tag: Option<String>,
    /// A list's id, or its name.
    #[validate(max_length(255))]
    pub list: Option<String>,
    /// Contacts created or updated by this import.
    pub import: Option<u64>,
    #[default]
    #[validate(max_length(64))]
    pub country: String,
    #[default]
    #[validate(max_length(255))]
    pub industry: String,
    #[default = 1]
    #[validate(min_value(1))]
    pub page: u32,
}

impl ContactFilters {
    pub fn condition(&self, organization_id: u64) -> Condition {
        let q = self.q.trim();
        let mut conditions = vec![Contact::in_organization(organization_id)];

        if !q.is_empty() {
            conditions.push(db::any([
                Contact::email.contains(q),
                Contact::first_name.contains(q),
                Contact::last_name.contains(q),
                Contact::company.contains(q),
            ]));
        }
        if let Some(status) = self.status {
            conditions.push(Contact::status.eq(status));
        }
        if let Some(verification) = self.verification {
            conditions.push(Contact::verification_status.eq(verification));
        }
        if let Some(tag) = self.tag.as_deref().map(str::trim).filter(|tag| !tag.is_empty()) {
            let tag_ids = db::table("tags")
                .select(["id"])
                .filter(col("organization_id").eq(organization_id) & id_or_name(tag));
            conditions.push(
                Contact::id.is_in(
                    db::table("contact_tag")
                        .select(["contact_id"])
                        .filter(col("tag_id").is_in(tag_ids)),
                ),
            );
        }
        if let Some(list) = self.list.as_deref().map(str::trim).filter(|list| !list.is_empty()) {
            let list_ids = db::table("contact_lists")
                .select(["id"])
                .filter(col("organization_id").eq(organization_id) & id_or_name(list));
            conditions.push(
                Contact::id.is_in(
                    db::table("contact_contact_list")
                        .select(["contact_id"])
                        .filter(col("contact_list_id").is_in(list_ids)),
                ),
            );
        }
        if let Some(import) = self.import {
            conditions.push(Contact::import_id.eq(import));
        }
        if !self.country.trim().is_empty() {
            conditions.push(Contact::country.eq(self.country.trim()));
        }
        if !self.industry.trim().is_empty() {
            conditions.push(Contact::industry.eq(self.industry.trim()));
        }

        db::all(conditions)
    }
}

fn id_or_name(value: &str) -> Condition {
    match value.parse::<u64>() {
        Ok(id) => col("id").eq(id),
        Err(_) => col("name").eq(value.to_owned()),
    }
}

pub async fn log_activity(
    contact: &Contact,
    user_id: Option<u64>,
    kind: &str,
    description: impl Into<String>,
    meta: Option<Value>,
) -> laravel::Result<()> {
    create!(ContactActivity {
        organization_id: contact.organization_id,
        contact_id: contact.id,
        user_id,
        kind,
        description: description.into(),
        meta,
        created_at: laravel::now(),
    })
    .await?;

    Ok(())
}

pub fn normalize_tag(name: &str) -> Option<String> {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let name: String = name.chars().take(64).collect();

    (!name.is_empty()).then_some(name)
}

pub fn split_tags(text: &str) -> Vec<String> {
    let mut tags: Vec<String> = text.split([',', ';', '|']).filter_map(normalize_tag).collect();
    tags.sort_by_key(|tag| tag.to_lowercase());
    tags.dedup_by_key(|tag| tag.to_lowercase());
    tags
}

/// Finds or creates the organization's tags by name, case-insensitively.
pub struct TagCache {
    organization_id: u64,
    ids: HashMap<String, u64>,
}

impl TagCache {
    pub async fn load(organization_id: u64) -> laravel::Result<Self> {
        let ids = Tag::query()
            .filter(Tag::organization_id.eq(organization_id))
            .get()
            .await?
            .into_iter()
            .map(|tag| (tag.name.to_lowercase(), tag.id))
            .collect();

        Ok(Self { organization_id, ids })
    }

    pub async fn ids(&mut self, names: &[String]) -> laravel::Result<Vec<u64>> {
        let mut ids = Vec::with_capacity(names.len());

        for name in names {
            let key = name.to_lowercase();

            let id = match self.ids.get(&key) {
                Some(id) => *id,
                None => {
                    let id = match create!(Tag {
                        organization_id: self.organization_id,
                        name
                    })
                    .await
                    {
                        Ok(tag) => tag.id,
                        Err(error) if db::is_unique_violation(&error) => Tag::query()
                            .filter(Tag::organization_id.eq(self.organization_id) & Tag::name.eq(name.as_str()))
                            .first()
                            .await?
                            .map(|tag| tag.id)
                            .ok_or(error)?,
                        Err(error) => return Err(error),
                    };
                    self.ids.insert(key, id);
                    id
                }
            };

            ids.push(id);
        }

        Ok(ids)
    }
}

pub async fn attach_tags(contact_ids: &[u64], tag_ids: &[u64]) -> laravel::Result<()> {
    let pairs: Vec<(u64, u64)> = contact_ids
        .iter()
        .flat_map(|contact_id| tag_ids.iter().map(move |tag_id| (*contact_id, *tag_id)))
        .collect();

    for chunk in pairs.chunks(1_000) {
        let rows: Vec<_> = chunk
            .iter()
            .map(|(contact_id, tag_id)| values! { contact_id: *contact_id, tag_id: *tag_id })
            .collect();
        db::table("contact_tag").insert_or_ignore(rows).await?;
    }

    Ok(())
}

/// The given ids that belong to the organization; anything else is dropped.
pub async fn ids_in_organization(ids: &[u64], organization_id: u64) -> laravel::Result<Vec<u64>> {
    let mut found = Vec::with_capacity(ids.len());
    for chunk in ids.chunks(1_000) {
        found.extend(
            Contact::query()
                .filter(Contact::in_organization(organization_id) & Contact::id.is_in(chunk.to_vec()))
                .pluck(Contact::id)
                .await?,
        );
    }
    Ok(found)
}

pub async fn attach_to_list(contact_ids: &[u64], list_id: u64) -> laravel::Result<()> {
    for chunk in contact_ids.chunks(1_000) {
        let rows: Vec<_> = chunk
            .iter()
            .map(|contact_id| values! { contact_id: *contact_id, contact_list_id: list_id })
            .collect();
        db::table("contact_contact_list").insert_or_ignore(rows).await?;
    }

    Ok(())
}

pub async fn touch_activity(contact: &mut Contact) -> laravel::Result<()> {
    update!(contact {
        last_activity_at: Some(laravel::now().timestamp())
    })
    .await
}

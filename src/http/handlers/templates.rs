use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::{Value, json};

use crate::models::{Template, TemplateCategory, TemplatePolicy, User};
use crate::support::{template, tenancy};

#[laravel::input]
#[validate(authorize(TemplatePolicy::create))]
pub struct NewTemplate {
    #[validate(required, max_length(255))]
    name: String,
    #[validate(required)]
    category: TemplateCategory,
    #[validate(max_length(2000))]
    notes: Option<String>,
    #[validate(max_length(255))]
    subject: Option<String>,
    #[validate(required, max_length(20000))]
    body: String,
}

#[laravel::input]
#[validate(authorize(TemplatePolicy::update, route("template")))]
pub struct EditTemplate {
    #[validate(required, max_length(255))]
    name: String,
    #[validate(required)]
    category: TemplateCategory,
    #[validate(max_length(2000))]
    notes: Option<String>,
    #[validate(max_length(255))]
    subject: Option<String>,
    #[validate(required, max_length(20000))]
    body: String,
}

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let organization_id = tenancy::organization_id(&user)?;
    let templates = Template::query()
        .filter(Template::organization_id.eq(organization_id))
        .order_by(Template::category.asc())
        .order_by(Template::name.asc())
        .get()
        .await?;

    // Subjects used by more than one template read as copy-paste to spam filters and to schools.
    let templates: Vec<Value> = templates
        .iter()
        .map(|item| {
            // Replies and threaded follow-ups have no subject of their own.
            let subject = if item.category == TemplateCategory::FirstEmail {
                item.subject.as_str()
            } else {
                "Re: thread"
            };
            let mut warnings = template::warnings(subject, &item.body, &[]);
            let duplicate = templates
                .iter()
                .any(|other| other.id != item.id && other.subject.trim().eq_ignore_ascii_case(item.subject.trim()));
            if duplicate && item.category == TemplateCategory::FirstEmail && !item.subject.trim().is_empty() {
                warnings.push("Another template has the same subject.".to_owned());
            }
            let mut value = json!(item);
            value["warnings"] = json!(warnings);
            value
        })
        .collect();

    Ok(inertia::render(
        "Templates/Index",
        props! {
            templates,
            "variables" => template::STANDARD,
            "canCreate" => user.can(TemplatePolicy::create, ()).await?,
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    form: ValidRequest<NewTemplate>,
) -> laravel::Result<Redirect> {
    let subject = form.subject.clone().unwrap_or_default();
    create!(Template {
        organization_id: tenancy::organization_id(&user)?,
        name: form.name.trim(),
        category: form.category,
        notes: form.notes.clone().filter(|notes| !notes.trim().is_empty()),
        subject: subject.trim(),
        body: form.body.trim_end(),
    })
    .await?;
    Ok(Redirect::back().with("status", "Template saved."))
}

pub async fn update(mut template: Template, form: ValidRequest<EditTemplate>) -> laravel::Result<Redirect> {
    let subject = form.subject.clone().unwrap_or_default();
    update!(template {
        name: form.name.trim(),
        category: form.category,
        notes: form.notes.clone().filter(|notes| !notes.trim().is_empty()),
        subject: subject.trim(),
        body: form.body.trim_end(),
    })
    .await?;
    Ok(Redirect::back().with("status", "Template saved."))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, template: Template) -> laravel::Result<Redirect> {
    user.authorize(TemplatePolicy::update, &template).await?;
    template.delete().await?;
    Ok(Redirect::back().with("status", "Template deleted."))
}

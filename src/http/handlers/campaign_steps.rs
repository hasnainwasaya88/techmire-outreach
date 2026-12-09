use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};

use crate::actions::campaigns;
use crate::models::{Campaign, CampaignPolicy, DelayUnit, SequenceStep, Template, User};

#[laravel::input]
#[validate(authorize(CampaignPolicy::update, route("campaign")))]
pub struct NewStep {
    /// Start from a saved template instead of a blank email.
    template_id: Option<u64>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct EditStep {
    #[validate(max_length(255))]
    subject: Option<String>,
    #[validate(required, max_length(20000))]
    body: String,
    #[validate(required, min_value(0), max_value(365))]
    delay_amount: i32,
    #[validate(required)]
    delay_unit: DelayUnit,
    reply_in_thread: bool,
}

async fn editable_campaign(user: &User, campaign_id: u64) -> laravel::Result<Campaign> {
    let campaign = Campaign::find_or_fail(campaign_id).await?;
    user.authorize(CampaignPolicy::update, &campaign).await?;
    if !campaign.is_editable() {
        invalid!(body => "Pause the campaign before changing its emails.");
    }
    Ok(campaign)
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    campaign: Campaign,
    form: ValidRequest<NewStep>,
) -> laravel::Result<Redirect> {
    let mut campaign = editable_campaign(&user, campaign.id).await?;
    let position = campaigns::steps(&campaign).await?.len() as i32 + 1;

    let template = match form.template_id {
        Some(id) => {
            Template::query()
                .filter(Template::id.eq(id) & Template::organization_id.eq(campaign.organization_id))
                .first()
                .await?
        }
        None => None,
    };
    let (subject, body) = match template {
        Some(template) => (template.subject, template.body),
        None if position == 1 => (
            "Quick question, {{first_name|there}}".to_owned(),
            "Hi {{first_name|there}},\n\n\n\nBest wishes,\n{{sender_name}}".to_owned(),
        ),
        None => (
            String::new(),
            "Hi {{first_name|there}},\n\n\n\n{{sender_first_name}}".to_owned(),
        ),
    };

    create!(SequenceStep {
        organization_id: campaign.organization_id,
        campaign_id: campaign.id,
        position,
        delay_amount: if position == 1 { 0 } else { 3 },
        delay_unit: DelayUnit::Days,
        delay_days: if position == 1 { 0 } else { 3 },
        reply_in_thread: position > 1,
        subject,
        body,
    })
    .await?;
    campaigns::clear_review(&mut campaign).await?;

    Ok(Redirect::back().with("status", format!("Step {position} added.")))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut step: SequenceStep,
    form: ValidRequest<EditStep>,
) -> laravel::Result<Redirect> {
    let mut campaign = editable_campaign(&user, step.campaign_id).await?;
    let subject = form.subject.clone().unwrap_or_default();
    let threaded = form.reply_in_thread && step.position > 1;
    if subject.trim().is_empty() && !threaded {
        invalid!(subject => "Add a subject, or send this step as a reply in the first email's thread.");
    }

    update!(step {
        subject: subject.trim(),
        body: form.body.trim_end(),
        delay_amount: form.delay_amount,
        delay_unit: form.delay_unit,
        delay_days: match form.delay_unit {
            DelayUnit::Days | DelayUnit::WorkingDays => form.delay_amount,
            DelayUnit::Hours => 0,
        },
        reply_in_thread: threaded,
    })
    .await?;
    campaigns::clear_review(&mut campaign).await?;

    Ok(Redirect::back().with("status", format!("Step {} saved.", step.position)))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, step: SequenceStep) -> laravel::Result<Redirect> {
    let mut campaign = editable_campaign(&user, step.campaign_id).await?;
    let position = step.position;
    step.delete().await?;

    // Close the gap so positions stay 1, 2, 3...
    for mut later in SequenceStep::query()
        .filter(SequenceStep::campaign_id.eq(campaign.id) & SequenceStep::position.gt(position))
        .order_by(SequenceStep::position.asc())
        .get()
        .await?
    {
        let new_position = later.position - 1;
        update!(later { position: new_position }).await?;
    }
    campaigns::clear_review(&mut campaign).await?;

    Ok(Redirect::back().with("status", format!("Step {position} removed.")))
}

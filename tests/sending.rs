mod common;

use app::actions::{campaigns, sending, suppression};
use app::models::{
    Campaign, CampaignStatus, Contact, ContactList, ContactStatus, DelayUnit, Enrollment, EnrollmentStatus, Mailbox,
    MailboxStatus, Message, MessageStatus, Organization, Role, SequenceStep, Suppression, SuppressionKind,
    SuppressionReason, User, VerificationStatus,
};
use app::support::mail_provider::{self, ErrorKind, ProviderError};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, ToSpan};

/// Monday 11 January 2027, 10:00 in London (GMT, so UTC too).
fn monday_morning() -> Timestamp {
    "2027-01-11T10:00:00Z".parse().expect("timestamp")
}

struct Setup {
    organization: Organization,
    owner: User,
    mailbox: Mailbox,
    campaign: Campaign,
    contacts: Vec<Contact>,
}

async fn setup(contacts: usize, daily_limit: i32, gap_seconds: i32) -> laravel::Result<Setup> {
    let mut organization = common::organization("Techmire").await?;
    update!(organization {
        sender_name: Some("Techmire Solutions".to_owned()),
    })
    .await?;
    let owner = common::member(&organization, Role::CampaignManager).await?;

    // Tests run side by side and share the fake outbox, so every sender address is unique.
    let sender = format!("sender-{}@techmire.example", laravel::str::random(12).to_lowercase());
    let mut mailbox = create!(Mailbox::factory() {
        organization_id: organization.id,
        email: sender.clone(),
        from_name: "Hassan Abbas",
        smtp_password: "secret",
    })
    .await?;
    update!(mailbox {
        status: MailboxStatus::Connected,
        is_active: true,
        daily_limit,
        min_gap_seconds: gap_seconds,
    })
    .await?;
    mail_provider::fake::install(&sender);

    let list = create!(ContactList {
        organization_id: organization.id,
        name: "Independent schools"
    })
    .await?;
    let mut people = Vec::new();
    for n in 0..contacts {
        let contact = create!(Contact::factory() {
            organization_id: organization.id,
            email: format!("head{n}.{}@school{n}.sch.uk", organization.id),
            first_name: Some(format!("Head{n}")),
            verification_status: VerificationStatus::Valid,
        })
        .await?;
        list.contacts().attach(&contact).await?;
        people.push(contact);
    }

    let campaign = create!(Campaign {
        organization_id: organization.id,
        owner_id: Some(owner.id),
        name: "Spring outreach",
        status: CampaignStatus::Draft,
        timezone: "Europe/London",
        working_days: "1,2,3,4,5",
        window_start: "09:00",
        window_end: "16:00",
        daily_limit: 100,
        stop_on_reply: true,
    })
    .await?;
    campaign.lists().attach(&list).await?;
    campaign.mailboxes().attach(&mailbox).await?;
    for (position, (subject, body, delay)) in [
        (
            "Quick question, {{first_name|there}}",
            "Hi {{first_name|there}},\n\nHello from {{sender_name}}.",
            0,
        ),
        ("", "Just following up, {{first_name|there}}.", 3),
    ]
    .into_iter()
    .enumerate()
    {
        create!(SequenceStep {
            organization_id: organization.id,
            campaign_id: campaign.id,
            position: position as i32 + 1,
            delay_amount: delay,
            delay_unit: DelayUnit::Days,
            reply_in_thread: position > 0,
            subject,
            body,
        })
        .await?;
    }

    Ok(Setup {
        organization,
        owner,
        mailbox,
        campaign,
        contacts: people,
    })
}

async fn launched(setup: &mut Setup) -> laravel::Result<()> {
    update!(setup.campaign {
        reviewed_by: Some(setup.owner.id),
        reviewed_at: Some(laravel::now().timestamp()),
    })
    .await?;
    campaigns::launch(&mut setup.campaign).await?;
    Ok(())
}

async fn outbound(campaign_id: u64) -> laravel::Result<Vec<Message>> {
    Message::query()
        .filter(Message::campaign_id.eq(campaign_id))
        .order_by(Message::id.asc())
        .get()
        .await
}

#[laravel::test]
async fn launch_needs_the_checklist_and_the_owners_review(app: Application) -> laravel::Result<()> {
    let setup = setup(2, 50, 0).await?;
    let colleague = common::member(&setup.organization, Role::CampaignManager).await?;
    let url = format!("/campaigns/{}", setup.campaign.id);

    app.post(format!("{url}/launch"))
        .acting_as(&setup.owner)
        .from(&url)
        .await
        .assert_redirect();
    assert_eq!(
        Campaign::find_or_fail(setup.campaign.id).await?.status,
        CampaignStatus::Draft
    );

    // Only the owner (or an admin) can sign it off.
    app.post(format!("{url}/review"))
        .acting_as(&colleague)
        .await
        .assert_forbidden();
    app.post(format!("{url}/review"))
        .acting_as(&setup.owner)
        .from(&url)
        .await
        .assert_redirect();

    app.post(format!("{url}/launch"))
        .acting_as(&setup.owner)
        .from(&url)
        .await
        .assert_redirect();
    let campaign = Campaign::find_or_fail(setup.campaign.id).await?;
    assert_eq!(campaign.status, CampaignStatus::Active);
    assert_eq!(
        Enrollment::query()
            .filter(Enrollment::campaign_id.eq(campaign.id))
            .count()
            .await?,
        2
    );

    app.get(&url)
        .acting_as(&setup.owner)
        .await
        .assert_inertia()
        .component("Campaigns/Show");

    Ok(())
}

#[laravel::test]
async fn another_organization_cannot_see_or_launch_a_campaign(app: Application) -> laravel::Result<()> {
    let setup = setup(1, 50, 0).await?;
    let other = common::organization("Elsewhere").await?;
    let outsider = common::member(&other, Role::OrgAdmin).await?;
    let url = format!("/campaigns/{}", setup.campaign.id);

    app.get(&url).acting_as(&outsider).await.assert_not_found();
    app.post(format!("{url}/launch"))
        .acting_as(&outsider)
        .await
        .assert_not_found();
    app.post(format!("{url}/review"))
        .acting_as(&outsider)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn each_step_is_sent_once_with_footer_and_unsubscribe_link(app: Application) -> laravel::Result<()> {
    app.travel_to(monday_morning());
    let mut setup = setup(2, 50, 0).await?;
    launched(&mut setup).await?;

    let first = sending::tick().await?;
    assert_eq!(first.sent, 2);
    // Running again (or twice at once) never sends a step twice.
    let again = sending::tick().await?;
    assert_eq!(again.sent, 0);

    let sent = mail_provider::fake::sent(&setup.mailbox.email);
    assert_eq!(sent.len(), 2);
    let email = &sent[0];
    assert!(email.subject.starts_with("Quick question, Head"));
    assert!(email.text.contains("Hello from Hassan Abbas."));
    // No postal address set: the footer is the company name, then the unsubscribe line.
    assert!(email.text.contains("\n--\nTechmire Solutions\nNot the right person"));
    assert!(email.text.contains("/u/"));
    assert!(
        email
            .unsubscribe_url
            .as_deref()
            .is_some_and(|url| url.contains("signature="))
    );
    assert!(email.message_id.as_deref().is_some_and(|id| !id.contains('<')));

    let messages = outbound(setup.campaign.id).await?;
    assert_eq!(messages.len(), 2);
    assert!(messages.iter().all(|message| message.status == MessageStatus::Sent));
    assert!(messages.iter().all(|message| message.conversation_id.is_some()));
    assert_eq!(
        messages[0].idempotency_key.as_deref(),
        Some(format!("enrollment:{}:step:1", messages[0].enrollment_id.unwrap_or_default()).as_str())
    );

    // The follow-up is due three days later, as a reply in the same thread.
    let enrollment = Enrollment::find_or_fail(messages[0].enrollment_id.unwrap_or_default()).await?;
    assert_eq!(enrollment.current_step, 1);
    assert_eq!(enrollment.next_send_at, Some(monday_morning() + 72.hours()));

    app.travel(72.hours());
    assert_eq!(sending::tick().await?.sent, 2);
    let follow_up = &mail_provider::fake::sent(&setup.mailbox.email)[2];
    assert!(follow_up.subject.starts_with("Re: Quick question"));
    assert_eq!(follow_up.in_reply_to, sent[0].message_id);

    let enrollment = Enrollment::find_or_fail(enrollment.id).await?;
    assert_eq!(enrollment.status, EnrollmentStatus::Completed);

    Ok(())
}

#[laravel::test]
async fn mailbox_daily_limit_and_gap_are_respected(app: Application) -> laravel::Result<()> {
    app.travel_to(monday_morning());
    let mut setup = setup(5, 2, 0).await?;
    launched(&mut setup).await?;

    assert_eq!(sending::tick().await?.sent, 2);
    assert_eq!(sending::tick().await?.sent, 0);
    let waiting = outbound(setup.campaign.id)
        .await?
        .iter()
        .filter(|message| message.status == MessageStatus::Scheduled)
        .count();
    assert_eq!(waiting, 3);

    // The next working day the limit resets.
    app.travel(24.hours());
    assert_eq!(sending::tick().await?.sent, 2);

    Ok(())
}

#[laravel::test]
async fn the_gap_between_sends_spaces_out_a_mailbox(app: Application) -> laravel::Result<()> {
    app.travel_to(monday_morning());
    let mut setup = setup(3, 50, 120).await?;
    launched(&mut setup).await?;

    assert_eq!(sending::tick().await?.sent, 1);
    app.travel(1.minutes());
    assert_eq!(sending::tick().await?.sent, 0);
    app.travel(5.minutes());
    assert_eq!(sending::tick().await?.sent, 1);

    Ok(())
}

#[laravel::test]
async fn two_workers_at_once_never_exceed_the_limit(app: Application) -> laravel::Result<()> {
    app.travel_to(monday_morning());
    let mut setup = setup(4, 1, 0).await?;
    launched(&mut setup).await?;
    sending::plan().await?;

    let mut first = sending::Summary::default();
    let mut second = sending::Summary::default();
    let (a, b) = tokio::join!(sending::deliver(&mut first), sending::deliver(&mut second));
    a?;
    b?;

    assert_eq!(first.sent + second.sent, 1);
    assert_eq!(mail_provider::fake::sent(&setup.mailbox.email).len(), 1);

    Ok(())
}

#[laravel::test]
async fn nothing_sends_outside_working_hours(app: Application) -> laravel::Result<()> {
    // Saturday.
    app.travel_to(monday_morning() - 48.hours());
    let mut setup = setup(1, 50, 0).await?;
    launched(&mut setup).await?;

    assert_eq!(sending::tick().await?.sent, 0);
    let enrollment = Enrollment::first_where(Enrollment::campaign_id.eq(setup.campaign.id))
        .await?
        .expect("enrollment");
    assert_eq!(
        enrollment.next_send_at,
        Some("2027-01-11T09:00:00Z".parse().expect("time"))
    );

    Ok(())
}

#[laravel::test]
async fn a_contact_suppressed_after_planning_is_not_emailed(app: Application) -> laravel::Result<()> {
    app.travel_to(monday_morning());
    let mut setup = setup(1, 50, 0).await?;
    launched(&mut setup).await?;
    sending::plan().await?;

    suppression::add(
        setup.organization.id,
        SuppressionKind::Domain,
        setup.contacts[0].email.split('@').nth(1).unwrap_or_default(),
        SuppressionReason::DoNotContact,
        None,
        None,
    )
    .await?;

    let mut summary = sending::Summary::default();
    sending::deliver(&mut summary).await?;
    assert_eq!(summary.sent, 0);
    assert!(mail_provider::fake::sent(&setup.mailbox.email).is_empty());
    assert_eq!(outbound(setup.campaign.id).await?[0].status, MessageStatus::Cancelled);

    Ok(())
}

#[laravel::test]
async fn unsubscribing_suppresses_the_contact_and_cancels_what_is_left(app: Application) -> laravel::Result<()> {
    app.travel_to(monday_morning());
    let mut setup = setup(1, 50, 0).await?;
    launched(&mut setup).await?;
    sending::tick().await?;

    let link = mail_provider::fake::sent(&setup.mailbox.email)[0]
        .unsubscribe_url
        .clone()
        .expect("unsubscribe url");
    let path = link.find("/u/").map(|start| link[start..].to_owned()).expect("path");

    app.get(&path)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Unsubscribe");
    app.get(path.replace("signature=", "signature=x"))
        .await
        .assert_forbidden();

    // The one-click POST from a mail provider: no session, no CSRF token.
    app.post(&path).await.assert_redirect();

    let contact = Contact::find_or_fail(setup.contacts[0].id).await?;
    assert_eq!(contact.status, ContactStatus::Unsubscribed);
    assert!(
        Suppression::query()
            .filter(Suppression::organization_id.eq(setup.organization.id) & Suppression::value.eq(&contact.email))
            .exists()
            .await?
    );
    let enrollment = Enrollment::first_where(Enrollment::contact_id.eq(contact.id))
        .await?
        .expect("enrollment");
    assert_eq!(enrollment.status, EnrollmentStatus::Unsubscribed);

    app.travel(72.hours());
    assert_eq!(sending::tick().await?.sent, 0);

    Ok(())
}

#[laravel::test]
async fn temporary_failures_retry_and_hard_bounces_suppress(app: Application) -> laravel::Result<()> {
    app.travel_to(monday_morning());
    let mut setup = setup(2, 50, 0).await?;
    launched(&mut setup).await?;
    let sender = setup.mailbox.email.clone();
    mail_provider::fake::reply_with(
        &sender,
        Err(ProviderError::new(ErrorKind::Connection, "try later").with_code(421)),
    );
    mail_provider::fake::reply_with(
        &sender,
        Err(ProviderError::new(ErrorKind::Rejected, "no such user").with_code(550)),
    );

    let summary = sending::tick().await?;
    assert_eq!(summary.failed, 2);
    let messages = outbound(setup.campaign.id).await?;
    let retrying = messages
        .iter()
        .find(|message| message.status == MessageStatus::Retrying)
        .expect("retrying");
    assert_eq!(retrying.next_attempt_at, Some(monday_morning() + 5.minutes()));
    let bounced = messages
        .iter()
        .find(|message| message.status == MessageStatus::Bounced)
        .expect("bounced");
    let contact = Contact::find_or_fail(bounced.contact_id.unwrap_or_default()).await?;
    assert_eq!(contact.status, ContactStatus::Bounced);

    app.travel(5.minutes());
    assert_eq!(sending::tick().await?.sent, 1);
    assert_eq!(Message::find_or_fail(retrying.id).await?.status, MessageStatus::Sent);

    Ok(())
}

#[laravel::test]
async fn an_auth_failure_pauses_the_mailbox_and_keeps_the_email(app: Application) -> laravel::Result<()> {
    app.travel_to(monday_morning());
    let mut setup = setup(2, 50, 0).await?;
    launched(&mut setup).await?;
    mail_provider::fake::reply_with(
        &setup.mailbox.email,
        Err(ProviderError::new(ErrorKind::Auth, "Username and Password not accepted").with_code(535)),
    );

    let summary = sending::tick().await?;
    assert_eq!(summary.sent, 0);
    assert_eq!(
        Mailbox::find_or_fail(setup.mailbox.id).await?.status,
        MailboxStatus::Paused
    );
    assert!(
        outbound(setup.campaign.id)
            .await?
            .iter()
            .all(|message| message.status == MessageStatus::Scheduled)
    );

    Ok(())
}

#[laravel::test]
async fn a_missing_variable_without_fallback_holds_the_email(app: Application) -> laravel::Result<()> {
    app.travel_to(monday_morning());
    let mut setup = setup(1, 50, 0).await?;
    let mut step =
        SequenceStep::first_where(SequenceStep::campaign_id.eq(setup.campaign.id) & SequenceStep::position.eq(1))
            .await?
            .expect("step");
    update!(step {
        body: "Hi {{first_name}}, how is {{trust}} doing?"
    })
    .await?;
    launched(&mut setup).await?;

    let summary = sending::tick().await?;
    assert_eq!(summary.held, 1);
    assert_eq!(summary.sent, 0);
    let message = &outbound(setup.campaign.id).await?[0];
    assert_eq!(message.status, MessageStatus::Held);
    assert!(message.held_reason.as_deref().unwrap_or_default().contains("{{trust}}"));

    Ok(())
}

#[laravel::test]
async fn emergency_stop_halts_every_campaign(app: Application) -> laravel::Result<()> {
    app.travel_to(monday_morning());
    let mut setup = setup(1, 50, 0).await?;
    launched(&mut setup).await?;
    let admin = common::member(&setup.organization, Role::OrgAdmin).await?;

    app.post("/sending-pause")
        .acting_as(&setup.owner)
        .await
        .assert_forbidden();
    app.post("/sending-pause")
        .acting_as(&admin)
        .from("/campaigns")
        .await
        .assert_redirect();
    assert_eq!(sending::tick().await?.sent, 0);

    app.delete("/sending-pause")
        .acting_as(&admin)
        .from("/campaigns")
        .await
        .assert_redirect();
    assert_eq!(sending::tick().await?.sent, 1);

    Ok(())
}

#[laravel::test]
async fn a_contact_is_in_one_live_campaign_at_a_time(_app: Application) -> laravel::Result<()> {
    let mut setup = setup(2, 50, 0).await?;
    launched(&mut setup).await?;

    let second = create!(Campaign {
        organization_id: setup.organization.id,
        name: "Second",
        status: CampaignStatus::Draft,
        timezone: "Europe/London",
        working_days: "1,2,3,4,5",
        window_start: "09:00",
        window_end: "16:00",
        daily_limit: 100,
    })
    .await?;
    for list in setup.campaign.lists().get().await? {
        second.lists().attach(&list).await?;
    }

    let audience = campaigns::audience(&second).await?;
    assert_eq!(audience.ready.len(), 0);
    assert_eq!(audience.in_other_campaign, 2);
    assert_eq!(campaigns::enroll(&second).await?, 0);

    Ok(())
}

#[laravel::test]
async fn admins_set_the_footer_address_in_settings(app: Application) -> laravel::Result<()> {
    let organization = common::organization("Techmire").await?;
    let admin = common::member(&organization, Role::OrgAdmin).await?;
    let manager = common::member(&organization, Role::CampaignManager).await?;
    let form = serde_json::json!({
        "retention_months": 24,
        "sender_name": "Techmire Solutions",
        "postal_address": "1 High Street, Leeds",
        "daily_send_limit": 300,
    });

    app.put("/settings")
        .acting_as(&manager)
        .json(form.clone())
        .await
        .assert_forbidden();
    app.put("/settings")
        .acting_as(&admin)
        .json(form)
        .await
        .assert_redirect();

    let saved = Organization::find_or_fail(organization.id).await?;
    assert_eq!(saved.postal_address.as_deref(), Some("1 High Street, Leeds"));
    assert_eq!(saved.sender_name.as_deref(), Some("Techmire Solutions"));
    assert_eq!(saved.daily_send_limit, 300);

    Ok(())
}

#[laravel::test]
async fn working_day_delays_skip_days_the_campaign_does_not_send(app: Application) -> laravel::Result<()> {
    use app::support::sending_window::Window;

    let setup = setup(1, 10, 0).await?;
    let step =
        SequenceStep::first_where(SequenceStep::campaign_id.eq(setup.campaign.id) & SequenceStep::position.eq(1))
            .await?
            .expect("step");
    app.put(format!("/steps/{}", step.id))
        .acting_as(&setup.owner)
        .json(serde_json::json!({
            "subject": "Hello", "body": "Hi", "delay_amount": 3, "delay_unit": "working_days", "reply_in_thread": false,
        }))
        .await
        .assert_redirect();
    let saved = SequenceStep::find_or_fail(step.id).await?;
    assert_eq!(saved.delay_unit, DelayUnit::WorkingDays);

    let window = Window::new("Europe/London", vec![1, 2, 3, 4, 5], "09:00", "16:00");
    // Thursday 10 Dec 2026, 10:00 London: 3 working days later is Tuesday 15 Dec, 10:00.
    let thursday: Timestamp = "2026-12-10T10:00:00Z".parse().expect("time");
    let due = window.add_working_days(thursday, 3);
    assert_eq!(due, "2026-12-15T10:00:00Z".parse::<Timestamp>().expect("time"));
    Ok(())
}

#[laravel::test]
async fn a_campaign_set_to_launch_when_reviewed_goes_live_on_review(app: Application) -> laravel::Result<()> {
    let setup = setup(2, 50, 0).await?;
    let admin = common::member(&setup.organization, Role::OrgAdmin).await?;
    let url = format!("/campaigns/{}", setup.campaign.id);

    // Only an admin can give the standing go-ahead.
    app.post(format!("{url}/auto-launch"))
        .acting_as(&setup.owner)
        .await
        .assert_forbidden();
    app.post(format!("{url}/auto-launch"))
        .acting_as(&admin)
        .from(&url)
        .await
        .assert_redirect();
    let campaign = Campaign::find_or_fail(setup.campaign.id).await?;
    assert!(campaign.launch_when_reviewed);
    assert_eq!(campaign.status, CampaignStatus::Draft);

    app.post(format!("{url}/review"))
        .acting_as(&setup.owner)
        .from(&url)
        .await
        .assert_redirect();
    let campaign = Campaign::find_or_fail(setup.campaign.id).await?;
    assert_eq!(campaign.status, CampaignStatus::Active);
    assert_eq!(
        Enrollment::query()
            .filter(Enrollment::campaign_id.eq(campaign.id))
            .count()
            .await?,
        2
    );
    Ok(())
}

#[laravel::test]
async fn without_the_flag_reviewing_does_not_launch(app: Application) -> laravel::Result<()> {
    let setup = setup(1, 50, 0).await?;
    let url = format!("/campaigns/{}", setup.campaign.id);
    app.post(format!("{url}/review"))
        .acting_as(&setup.owner)
        .from(&url)
        .await
        .assert_redirect();
    assert_eq!(
        Campaign::find_or_fail(setup.campaign.id).await?.status,
        CampaignStatus::Draft
    );
    Ok(())
}

#[laravel::test]
async fn queued_emails_get_unsubscribe_links_for_the_current_address(app: Application) -> laravel::Result<()> {
    use app::actions::unsubscribe_links;
    use app::support::signed_urls;

    app.travel_to(monday_morning());
    let mut setup = setup(2, 1, 0).await?;
    launched(&mut setup).await?;
    // The limit lets one go out; the other waits, rendered.
    assert_eq!(sending::tick().await?.sent, 1);

    // Both were written while the app lived at an old tunnel address.
    let old = "https://old-tunnel.example";
    let mut messages = outbound(setup.campaign.id).await?;
    for message in &mut messages {
        let token = message.unsubscribe_token.clone().expect("token");
        let current = sending::unsubscribe_url(&token)?;
        let legacy = signed_urls::sign_for(old, &format!("/u/{token}"))?;
        let body = message.body.clone().unwrap_or_default().replace(&current, &legacy);
        assert!(body.contains(old));
        update!(message { body: Some(body) }).await?;
    }
    let sent = messages.iter().find(|m| m.status == MessageStatus::Sent).expect("sent");
    let waiting = messages
        .iter()
        .find(|m| m.status != MessageStatus::Sent)
        .expect("waiting");

    // A link signed for the old address isn't valid here unless that address is listed as legacy.
    let legacy_link = signed_urls::sign_for(
        old,
        &format!("/u/{}", waiting.unsubscribe_token.clone().expect("token")),
    )?;
    let path = legacy_link.trim_start_matches(old);
    app.get(path).await.assert_forbidden();
    let (path_only, query) = path.split_once('?').expect("query");
    assert!(signed_urls::valid_for_any(&[old.to_owned()], path_only, Some(query)));
    assert!(!signed_urls::valid_for_any(
        &["https://elsewhere.example".to_owned()],
        path_only,
        Some(query)
    ));

    // A dry run counts without saving.
    let dry = unsubscribe_links::refresh(true).await?;
    assert!(dry.changed >= 1);
    assert!(
        Message::find_or_fail(waiting.id)
            .await?
            .body
            .unwrap_or_default()
            .contains(old)
    );

    unsubscribe_links::refresh(false).await?;
    let token = waiting.unsubscribe_token.clone().expect("token");
    let body = Message::find_or_fail(waiting.id).await?.body.unwrap_or_default();
    assert!(!body.contains(old));
    assert!(body.contains(&sending::unsubscribe_url(&token)?));
    assert!(body.contains("\nNot the right person, or rather not hear from us? Unsubscribe: "));
    // What was already sent is left as it went out.
    assert!(
        Message::find_or_fail(sent.id)
            .await?
            .body
            .unwrap_or_default()
            .contains(old)
    );

    // The new link works, and a second run has nothing to do for this message.
    let link = sending::unsubscribe_url(&token)?;
    let new_path = &link[link.find("/u/").expect("path")..];
    app.get(new_path).await.assert_ok();
    unsubscribe_links::refresh(false).await?;
    assert_eq!(Message::find_or_fail(waiting.id).await?.body.unwrap_or_default(), body);

    Ok(())
}

#[test]
fn replace_link_swaps_only_the_unsubscribe_url() {
    use app::actions::unsubscribe_links::replace_link;
    let body = "Hello\n\n--\nTechmire Solutions\nUnsubscribe: https://old.example/u/abc?signature=1f\nBye";
    assert_eq!(
        replace_link(body, "abc", "https://new.example/u/abc?signature=2e").as_deref(),
        Some("Hello\n\n--\nTechmire Solutions\nUnsubscribe: https://new.example/u/abc?signature=2e\nBye")
    );
    assert_eq!(
        replace_link(body, "zzz", "https://new.example/u/zzz?signature=2e"),
        None
    );
    assert_eq!(
        replace_link(body, "abc", "https://old.example/u/abc?signature=1f"),
        None
    );
}

#[laravel::test]
async fn only_verified_valid_addresses_are_emailed(app: Application) -> laravel::Result<()> {
    app.travel_to(monday_morning());
    let mut setup = setup(4, 50, 0).await?;
    // 0 valid, 1 risky (catch-all), 2 never checked; 3 valid until it turns risky after launch.
    for (index, status) in [(1, VerificationStatus::Risky), (2, VerificationStatus::Unverified)] {
        let mut contact = setup.contacts[index].clone();
        update!(contact {
            verification_status: status
        })
        .await?;
    }

    let audience = campaigns::audience(&setup.campaign).await?;
    assert_eq!(audience.ready.len(), 2);
    assert_eq!(audience.not_verified_valid, 2);

    launched(&mut setup).await?;
    let mut turned = setup.contacts[3].clone();
    update!(turned {
        verification_status: VerificationStatus::Risky
    })
    .await?;

    assert_eq!(sending::tick().await?.sent, 1);
    let sent = mail_provider::fake::sent(&setup.mailbox.email);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].to, setup.contacts[0].email);
    // The email queued before its address turned risky is cancelled, saying why.
    let cancelled = Message::first_where(Message::contact_id.eq(turned.id))
        .await?
        .expect("queued email");
    assert_eq!(cancelled.status, MessageStatus::Cancelled);
    assert_eq!(cancelled.last_error.as_deref(), Some("Email check is not valid."));

    Ok(())
}

#[laravel::test]
async fn an_admin_can_let_a_campaign_email_risky_addresses(app: Application) -> laravel::Result<()> {
    app.travel_to(monday_morning());
    let setup = setup(2, 50, 0).await?;
    let mut risky = setup.contacts[1].clone();
    update!(risky {
        verification_status: VerificationStatus::Risky
    })
    .await?;
    let admin = common::member(&setup.organization, Role::OrgAdmin).await?;
    let url = format!("/campaigns/{}", setup.campaign.id);

    app.post(format!("{url}/risky-addresses"))
        .acting_as(&setup.owner)
        .await
        .assert_forbidden();
    app.post(format!("{url}/risky-addresses"))
        .acting_as(&admin)
        .from(&url)
        .await
        .assert_redirect();
    let campaign = Campaign::find_or_fail(setup.campaign.id).await?;
    assert!(campaign.include_risky);
    assert!(
        app::models::AuditLog::first_where(app::models::AuditLog::action.eq("campaign.include_risky"))
            .await?
            .is_some()
    );
    let audience = campaigns::audience(&campaign).await?;
    assert_eq!((audience.ready.len(), audience.not_verified_valid), (2, 0));

    app.delete(format!("{url}/risky-addresses"))
        .acting_as(&admin)
        .from(&url)
        .await
        .assert_redirect();
    let campaign = Campaign::find_or_fail(setup.campaign.id).await?;
    assert!(!campaign.include_risky);
    assert_eq!(campaigns::audience(&campaign).await?.not_verified_valid, 1);
    Ok(())
}

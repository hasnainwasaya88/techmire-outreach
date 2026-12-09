mod common;

use app::actions::inbox::{self, fresh_text};
use app::models::{
    Campaign, Contact, ContactStatus, Conversation, Direction, Enrollment, EnrollmentStatus, InboxCategory,
    InboxMessage, Mailbox, MailboxStatus, MailboxSync, Message, MessageStatus, Role, Suppression,
};
use app::support::mail_provider::{self, inbox::fake};
use laravel::model::create;
use laravel::testing::prelude::*;

fn email(headers: &str, body: &str) -> String {
    format!(
        "{}\r\n\r\n{}",
        headers.trim().replace('\n', "\r\n"),
        body.replace('\n', "\r\n")
    )
}

fn reply_to(sent_id: &str, from: &str, body: &str) -> String {
    email(
        &format!(
            "From: Jane Head <{from}>
To: hassan@techmiresolutions.co.uk
Subject: Re: Your school's website
Date: Wed, 09 Dec 2026 10:00:00 +0000
Message-ID: <reply-{sent_id}>
In-Reply-To: <{sent_id}>
References: <{sent_id}>
Content-Type: text/plain; charset=utf-8"
        ),
        body,
    )
}

#[test]
fn a_plain_answer_is_a_reply_even_when_it_quotes_our_unsubscribe_line() {
    let raw = reply_to(
        "abc@techmiresolutions.co.uk",
        "head@oak.sch.uk",
        "Thanks, can you call me on Friday?\n\nOn Tue, 8 Dec 2026, Hassan wrote:\n> Hello\n> To unsubscribe, reply STOP.",
    );
    let incoming = inbox::read(raw.as_bytes()).unwrap();

    assert_eq!(incoming.category, InboxCategory::Reply);
    assert_eq!(incoming.from_email.as_deref(), Some("head@oak.sch.uk"));
    assert_eq!(incoming.from_name.as_deref(), Some("Jane Head"));
    assert_eq!(incoming.in_reply_to.as_deref(), Some("abc@techmiresolutions.co.uk"));
    assert_eq!(
        incoming.message_id.as_deref(),
        Some("reply-abc@techmiresolutions.co.uk")
    );
    assert_eq!(fresh_text(&incoming.body), "Thanks, can you call me on Friday?");
}

#[test]
fn removal_requests_are_unsubscribes() {
    for body in [
        "Please remove me from your mailing list.",
        "Unsubscribe",
        "We are not interested, please stop emailing us.",
        "Take us off your list thanks",
    ] {
        let raw = reply_to("abc@x", "head@oak.sch.uk", body);
        assert_eq!(
            inbox::read(raw.as_bytes()).unwrap().category,
            InboxCategory::Unsubscribe,
            "{body}"
        );
    }
}

#[test]
fn out_of_office_messages_are_auto_replies() {
    let with_header = email(
        "From: head@oak.sch.uk
Subject: Re: Your school's website
Auto-Submitted: auto-replied
Message-ID: <ooo1@oak.sch.uk>",
        "I am away until January. Please remove me only if urgent.",
    );
    assert_eq!(
        inbox::read(with_header.as_bytes()).unwrap().category,
        InboxCategory::AutoReply
    );

    let by_subject = email(
        "From: head@oak.sch.uk
Subject: Automatic reply: Your school's website
Message-ID: <ooo2@oak.sch.uk>",
        "Thank you for your email. The office is closed for the holidays.",
    );
    assert_eq!(
        inbox::read(by_subject.as_bytes()).unwrap().category,
        InboxCategory::AutoReply
    );
}

const GMAIL_BOUNCE: &str = "From: Mail Delivery Subsystem <mailer-daemon@googlemail.com>
To: hassan@techmiresolutions.co.uk
Subject: Delivery Status Notification (Failure)
Message-ID: <dsn-1@mx.google.com>
Content-Type: multipart/report; report-type=delivery-status; boundary=\"b1\"

--b1
Content-Type: text/plain; charset=UTF-8

Address not found

Your message wasn't delivered to old.head@oak.sch.uk because the address couldn't be found.

--b1
Content-Type: message/delivery-status

Reporting-MTA: dns; googlemail.com

Final-Recipient: rfc822; old.head@oak.sch.uk
Action: failed
Status: 5.1.1

--b1
Content-Type: message/rfc822

From: Hassan <hassan@techmiresolutions.co.uk>
To: old.head@oak.sch.uk
Subject: Your school's website
Message-ID: <sent-1@techmiresolutions.co.uk>

Hello
--b1--
";

#[test]
fn delivery_reports_are_bounces_with_the_failed_address_and_original_message() {
    let incoming = inbox::read(GMAIL_BOUNCE.replace('\n', "\r\n").as_bytes()).unwrap();

    assert_eq!(incoming.category, InboxCategory::Bounce);
    assert_eq!(incoming.failed_recipient.as_deref(), Some("old.head@oak.sch.uk"));
    assert_eq!(incoming.bounced_ids, vec!["sent-1@techmiresolutions.co.uk".to_owned()]);

    let delayed = GMAIL_BOUNCE
        .replace("(Failure)", "(Delay)")
        .replace("Action: failed", "Action: delayed")
        .replace("Status: 5.1.1", "Status: 4.4.1");
    assert_eq!(
        inbox::read(delayed.as_bytes()).unwrap().category,
        InboxCategory::SoftBounce
    );
}

#[test]
fn reply_prefixes_are_stripped_from_subjects() {
    assert_eq!(inbox::strip_reply_prefix("RE: Fwd: re: Hello"), "Hello");
    assert_eq!(inbox::strip_reply_prefix("Results"), "Results");
}

struct Outreach {
    mailbox: Mailbox,
    contact: Contact,
    enrollment: Enrollment,
    sent: Message,
    queued: Message,
}

async fn outreach(organization_id: u64, mailbox_email: &str, contact_email: &str) -> laravel::Result<Outreach> {
    let mailbox = create!(Mailbox::factory() {
        organization_id,
        email: mailbox_email,
        smtp_password: "smtp-secret",
        imap_password: "imap-secret",
        status: MailboxStatus::Connected,
    })
    .await?;
    let contact = create!(Contact::factory() {
        organization_id,
        email: contact_email,
        company: Some("Oak Academy".to_owned()),
    })
    .await?;
    let campaign = create!(Campaign {
        organization_id,
        name: "Websites for schools"
    })
    .await?;
    let enrollment = create!(Enrollment {
        organization_id,
        campaign_id: campaign.id,
        contact_id: contact.id,
        mailbox_id: Some(mailbox.id),
    })
    .await?;
    let message = |status: MessageStatus, step: i32, id: Option<String>| {
        create!(Message {
            organization_id,
            enrollment_id: Some(enrollment.id),
            contact_id: Some(contact.id),
            campaign_id: Some(campaign.id),
            mailbox_id: Some(mailbox.id),
            direction: Direction::Outbound,
            step: Some(step),
            status: status,
            message_id: id,
            to_email: Some(contact_email.to_owned()),
            subject: Some("Your school's website".to_owned()),
        })
    };
    let sent = message(
        MessageStatus::Sent,
        1,
        Some(format!("sent-{}@techmire.test", contact.id)),
    )
    .await?;
    let queued = message(MessageStatus::Queued, 2, None).await?;

    Ok(Outreach {
        mailbox,
        contact,
        enrollment,
        sent,
        queued,
    })
}

#[laravel::test]
async fn a_reply_is_threaded_to_what_we_sent_and_stops_the_sequence(_app: Application) -> laravel::Result<()> {
    let school = common::organization("Techmire").await?;
    let o = outreach(school.id, "inbox-a@techmire.test", "head@oak.sch.uk").await?;
    let sent_id = o.sent.message_id.clone().unwrap();

    fake::deliver(
        &o.mailbox.email,
        &reply_to(&sent_id, "head@oak.sch.uk", "Sounds good, send prices."),
    );
    // Mail from someone who isn't a contact stays out of the inbox.
    fake::deliver(
        &o.mailbox.email,
        &email(
            "From: news@vendor.example\nSubject: Our newsletter\nMessage-ID: <n1@vendor.example>",
            "Hi",
        ),
    );

    let report = inbox::sync_mailbox(&o.mailbox).await?;
    assert_eq!((report.stored, report.ignored), (1, 1));

    let reply = InboxMessage::query()
        .filter(InboxMessage::direction.eq(Direction::Inbound))
        .first()
        .await?
        .unwrap();
    assert_eq!(reply.contact_id, Some(o.contact.id));
    assert_eq!(reply.enrollment_id, Some(o.enrollment.id));
    assert_eq!(reply.category, Some(InboxCategory::Reply));
    assert_eq!(reply.status, MessageStatus::Received);

    let conversation = Conversation::find_or_fail(reply.conversation_id.unwrap()).await?;
    assert!(conversation.is_unread);
    assert_eq!(conversation.subject.as_deref(), Some("Your school's website"));
    // The earlier send joins the same conversation.
    assert_eq!(
        InboxMessage::find_or_fail(o.sent.id).await?.conversation_id,
        Some(conversation.id)
    );

    assert_eq!(
        Enrollment::find_or_fail(o.enrollment.id).await?.status,
        EnrollmentStatus::Replied
    );
    assert_eq!(
        Message::find_or_fail(o.queued.id).await?.status,
        MessageStatus::Cancelled
    );

    // The next sync starts after what it already read, and a re-delivered copy isn't stored twice.
    assert_eq!(MailboxSync::find_or_fail(o.mailbox.id).await?.last_imap_uid, Some(2));
    fake::deliver(
        &o.mailbox.email,
        &reply_to(&sent_id, "head@oak.sch.uk", "Sounds good, send prices."),
    );
    let report = inbox::sync_mailbox(&o.mailbox).await?;
    assert_eq!((report.stored, report.ignored), (0, 1));

    Ok(())
}

#[laravel::test]
async fn an_unsubscribe_reply_suppresses_the_address(_app: Application) -> laravel::Result<()> {
    let school = common::organization("Techmire").await?;
    let o = outreach(school.id, "inbox-b@techmire.test", "bursar@elm.sch.uk").await?;

    fake::deliver(
        &o.mailbox.email,
        &reply_to(
            o.sent.message_id.as_deref().unwrap(),
            "bursar@elm.sch.uk",
            "Please remove me.",
        ),
    );
    inbox::sync_mailbox(&o.mailbox).await?;

    assert!(
        Suppression::query()
            .filter(Suppression::organization_id.eq(school.id) & Suppression::value.eq("bursar@elm.sch.uk"))
            .exists()
            .await?
    );
    assert_eq!(
        Contact::find_or_fail(o.contact.id).await?.status,
        ContactStatus::Unsubscribed
    );
    assert_eq!(
        Enrollment::find_or_fail(o.enrollment.id).await?.status,
        EnrollmentStatus::Unsubscribed
    );

    Ok(())
}

#[laravel::test]
async fn a_hard_bounce_marks_the_send_bounced_and_suppresses_it(_app: Application) -> laravel::Result<()> {
    let school = common::organization("Techmire").await?;
    let o = outreach(school.id, "inbox-c@techmire.test", "old.head@oak.sch.uk").await?;
    let sent_id = o.sent.message_id.clone().unwrap();

    fake::deliver(
        &o.mailbox.email,
        &GMAIL_BOUNCE.replace("sent-1@techmiresolutions.co.uk", &sent_id),
    );
    inbox::sync_mailbox(&o.mailbox).await?;

    assert_eq!(Message::find_or_fail(o.sent.id).await?.status, MessageStatus::Bounced);
    assert_eq!(
        Contact::find_or_fail(o.contact.id).await?.status,
        ContactStatus::Bounced
    );
    assert_eq!(
        Enrollment::find_or_fail(o.enrollment.id).await?.status,
        EnrollmentStatus::Bounced
    );

    Ok(())
}

#[laravel::test]
async fn an_auto_reply_leaves_the_sequence_running(_app: Application) -> laravel::Result<()> {
    let school = common::organization("Techmire").await?;
    let o = outreach(school.id, "inbox-d@techmire.test", "head@ash.sch.uk").await?;
    let sent_id = o.sent.message_id.clone().unwrap();

    fake::deliver(
        &o.mailbox.email,
        &email(
            &format!(
                "From: head@ash.sch.uk\nSubject: Out of Office: Your school's website\nIn-Reply-To: <{sent_id}>\nMessage-ID: <ooo@ash.sch.uk>"
            ),
            "Back on Monday.",
        ),
    );
    inbox::sync_mailbox(&o.mailbox).await?;

    assert_eq!(
        Enrollment::find_or_fail(o.enrollment.id).await?.status,
        EnrollmentStatus::Active
    );
    assert_eq!(Message::find_or_fail(o.queued.id).await?.status, MessageStatus::Queued);

    Ok(())
}

#[laravel::test]
async fn a_failed_sync_is_recorded_and_released(_app: Application) -> laravel::Result<()> {
    let school = common::organization("Techmire").await?;
    let o = outreach(school.id, "inbox-e@techmire.test", "head@yew.sch.uk").await?;

    fake::fail(
        &o.mailbox.email,
        mail_provider::ProviderError::new(mail_provider::ErrorKind::Auth, "IMAP: login refused"),
    );
    let report = inbox::sync_mailbox(&o.mailbox).await?;
    assert!(report.error.is_some());

    let state = MailboxSync::find_or_fail(o.mailbox.id).await?;
    assert!(state.sync_started_at.is_none());
    assert!(state.sync_error.unwrap().contains("login refused"));

    Ok(())
}

#[laravel::test]
async fn the_inbox_lists_replies_and_sends_threaded_answers(app: Application) -> laravel::Result<()> {
    let school = common::organization("Techmire").await?;
    let other = common::organization("Other").await?;
    let user = common::member(&school, Role::SalesRep).await?;
    let outsider = common::member(&other, Role::OrgAdmin).await?;
    let o = outreach(school.id, "inbox-f@techmire.test", "head@pine.sch.uk").await?;
    let sent_id = o.sent.message_id.clone().unwrap();

    fake::deliver(
        &o.mailbox.email,
        &reply_to(&sent_id, "head@pine.sch.uk", "Yes please, Thursday works."),
    );
    inbox::sync_mailbox(&o.mailbox).await?;
    let conversation = Conversation::query()
        .filter(Conversation::organization_id.eq(school.id))
        .first()
        .await?
        .unwrap();

    app.get("/inbox")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Inbox/Index")
        .has_count("conversations.data", 1)
        .equals("conversations.data.0.contact.email", "head@pine.sch.uk")
        .equals("conversations.data.0.snippet", "Yes please, Thursday works.");

    app.get(format!("/inbox/{}", conversation.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("selected.messages", 2)
        .equals("selected.can_reply", true);
    assert!(!Conversation::find_or_fail(conversation.id).await?.is_unread);

    app.get(format!("/inbox/{}", conversation.id))
        .acting_as(&outsider)
        .await
        .assert_not_found();

    mail_provider::fake::install(&o.mailbox.email);
    app.post(format!("/inbox/{}/replies", conversation.id))
        .acting_as(&user)
        .form([("body", "Great, I'll call at 10.")])
        .await
        .assert_redirect();

    let sent = mail_provider::fake::sent(&o.mailbox.email);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].to, "head@pine.sch.uk");
    assert_eq!(sent[0].subject, "Re: Your school's website");
    assert_eq!(
        sent[0].in_reply_to.as_deref(),
        Some(format!("reply-{sent_id}").as_str())
    );
    assert!(sent[0].references.as_deref().unwrap().contains(&sent_id));

    let stored = InboxMessage::query()
        .filter(InboxMessage::conversation_id.eq(conversation.id) & InboxMessage::sent_by.eq(user.id))
        .first()
        .await?
        .unwrap();
    assert_eq!(stored.status, MessageStatus::Sent);

    Ok(())
}

#[laravel::test]
async fn reclassifying_a_reply_as_unsubscribe_suppresses_the_contact(app: Application) -> laravel::Result<()> {
    let school = common::organization("Techmire").await?;
    let user = common::member(&school, Role::CampaignManager).await?;
    let analyst = common::member(&school, Role::Analyst).await?;
    let o = outreach(school.id, "inbox-g@techmire.test", "head@birch.sch.uk").await?;

    fake::deliver(
        &o.mailbox.email,
        &reply_to(
            o.sent.message_id.as_deref().unwrap(),
            "head@birch.sch.uk",
            "We have a supplier already.",
        ),
    );
    inbox::sync_mailbox(&o.mailbox).await?;
    let reply = InboxMessage::query()
        .filter(InboxMessage::direction.eq(Direction::Inbound) & InboxMessage::organization_id.eq(school.id))
        .first()
        .await?
        .unwrap();

    app.put(format!("/inbox/messages/{}/category", reply.id))
        .acting_as(&analyst)
        .form([("category", "unsubscribe")])
        .await
        .assert_forbidden();

    app.put(format!("/inbox/messages/{}/category", reply.id))
        .acting_as(&user)
        .form([("category", "unsubscribe")])
        .await
        .assert_redirect();

    assert_eq!(
        InboxMessage::find_or_fail(reply.id).await?.category,
        Some(InboxCategory::Unsubscribe)
    );
    assert_eq!(
        Contact::find_or_fail(o.contact.id).await?.status,
        ContactStatus::Unsubscribed
    );

    Ok(())
}

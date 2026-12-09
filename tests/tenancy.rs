mod common;

use app::models::{AuditLog, Contact, Role};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn contact_in(organization_id: u64, email: &str) -> laravel::Result<Contact> {
    create!(Contact::factory() { organization_id, email }).await
}

#[laravel::test]
async fn a_user_only_sees_their_own_organizations_contacts(app: Application) -> laravel::Result<()> {
    let school_a = common::organization("School A").await?;
    let school_b = common::organization("School B").await?;
    let user = common::member(&school_a, Role::OrgAdmin).await?;

    contact_in(school_a.id, "head@a.example").await?;
    contact_in(school_b.id, "head@b.example").await?;

    app.get("/contacts")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Contacts/Index")
        .has_count("contacts.data", 1)
        .equals("contacts.data.0.email", "head@a.example");

    Ok(())
}

#[laravel::test]
async fn another_organizations_contact_is_not_found(app: Application) -> laravel::Result<()> {
    let school_a = common::organization("School A").await?;
    let school_b = common::organization("School B").await?;
    let user = common::member(&school_a, Role::OrgAdmin).await?;
    let foreign = contact_in(school_b.id, "head@b.example").await?;

    app.get(format!("/contacts/{}", foreign.id))
        .acting_as(&user)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn another_organizations_contact_cannot_be_updated(app: Application) -> laravel::Result<()> {
    let school_a = common::organization("School A").await?;
    let school_b = common::organization("School B").await?;
    let user = common::member(&school_a, Role::OrgAdmin).await?;
    let foreign = contact_in(school_b.id, "head@b.example").await?;

    app.put(format!("/contacts/{}", foreign.id))
        .acting_as(&user)
        .form([("first_name", "Hijacked")])
        .await
        .assert_not_found();

    let unchanged = Contact::find_or_fail(foreign.id).await?;
    assert_ne!(unchanged.first_name.as_deref(), Some("Hijacked"));

    Ok(())
}

#[laravel::test]
async fn another_organizations_contact_cannot_be_deleted(app: Application) -> laravel::Result<()> {
    let school_a = common::organization("School A").await?;
    let school_b = common::organization("School B").await?;
    let user = common::member(&school_a, Role::OrgAdmin).await?;
    let foreign = contact_in(school_b.id, "head@b.example").await?;

    app.delete(format!("/contacts/{}", foreign.id))
        .acting_as(&user)
        .await
        .assert_not_found();

    assert!(Contact::find(foreign.id).await?.is_some());

    Ok(())
}

#[laravel::test]
async fn contacts_are_created_in_the_users_organization_and_audited(app: Application) -> laravel::Result<()> {
    let school_a = common::organization("School A").await?;
    let user = common::member(&school_a, Role::CampaignManager).await?;

    app.post("/contacts")
        .acting_as(&user)
        .form([("email", "Bursar@Example.org"), ("company", "Oakfield Academy")])
        .await
        .assert_redirect();

    let contact = Contact::first_where(Contact::email.eq("bursar@example.org"))
        .await?
        .expect("contact created");
    assert_eq!(contact.organization_id, school_a.id);

    let log = AuditLog::first_where(AuditLog::action.eq("contact.created"))
        .await?
        .expect("audit entry");
    assert_eq!(log.organization_id, Some(school_a.id));
    assert_eq!(log.user_id, Some(user.id));
    assert_eq!(log.subject_id, Some(contact.id));

    Ok(())
}

#[laravel::test]
async fn the_same_email_may_exist_in_two_organizations(app: Application) -> laravel::Result<()> {
    let school_a = common::organization("School A").await?;
    let school_b = common::organization("School B").await?;
    let user = common::member(&school_a, Role::OrgAdmin).await?;
    contact_in(school_b.id, "shared@example.org").await?;

    app.post("/contacts")
        .acting_as(&user)
        .form([("email", "shared@example.org")])
        .await
        .assert_redirect();

    assert_eq!(
        Contact::query()
            .filter(Contact::email.eq("shared@example.org"))
            .count()
            .await?,
        2
    );

    Ok(())
}

#[laravel::test]
async fn roles_without_the_ability_are_forbidden(app: Application) -> laravel::Result<()> {
    let school_a = common::organization("School A").await?;
    let rep = common::member(&school_a, Role::SalesRep).await?;
    let contact = contact_in(school_a.id, "head@a.example").await?;

    app.delete(format!("/contacts/{}", contact.id))
        .acting_as(&rep)
        .await
        .assert_forbidden();
    app.get("/audit-logs").acting_as(&rep).await.assert_forbidden();

    assert!(Contact::find(contact.id).await?.is_some());

    Ok(())
}

#[laravel::test]
async fn analysts_can_read_their_organizations_audit_log(app: Application) -> laravel::Result<()> {
    let school_a = common::organization("School A").await?;
    let school_b = common::organization("School B").await?;
    let analyst = common::member(&school_a, Role::Analyst).await?;

    create!(AuditLog {
        organization_id: school_a.id,
        action: "ours",
        created_at: laravel::now()
    })
    .await?;
    create!(AuditLog {
        organization_id: school_b.id,
        action: "theirs",
        created_at: laravel::now()
    })
    .await?;

    app.get("/audit-logs")
        .acting_as(&analyst)
        .await
        .assert_ok()
        .assert_inertia()
        .component("AuditLogs/Index")
        .has_count("entries", 1)
        .equals("entries.0.action", "ours");

    Ok(())
}

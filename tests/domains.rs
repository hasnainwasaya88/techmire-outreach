mod common;

use app::actions::domains;
use app::models::{AuditLog, Domain, Mailbox, RecordStatus, Role};
use app::support::dns::{self, Snapshot};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn domain_in(organization_id: u64, name: &str) -> laravel::Result<Domain> {
    create!(Domain::factory() { organization_id, name }).await
}

#[laravel::test]
async fn a_user_only_sees_their_own_organizations_domains(app: Application) -> laravel::Result<()> {
    let school_a = common::organization("School A").await?;
    let school_b = common::organization("School B").await?;
    let user = common::member(&school_a, Role::OrgAdmin).await?;

    domain_in(school_a.id, "a.example").await?;
    domain_in(school_b.id, "b.example").await?;

    app.get("/domains")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Domains/Index")
        .has_count("domains", 1)
        .equals("domains.0.name", "a.example");

    Ok(())
}

#[laravel::test]
async fn another_organizations_domain_is_not_found_for_any_action(app: Application) -> laravel::Result<()> {
    let school_a = common::organization("School A").await?;
    let school_b = common::organization("School B").await?;
    let user = common::member(&school_a, Role::OrgAdmin).await?;
    let foreign = domain_in(school_b.id, "b.example").await?;

    app.get(format!("/domains/{}", foreign.id))
        .acting_as(&user)
        .await
        .assert_not_found();
    app.put(format!("/domains/{}", foreign.id))
        .acting_as(&user)
        .form([("dkim_selector", "hijacked"), ("daily_limit", "5")])
        .await
        .assert_not_found();
    app.post(format!("/domains/{}/checks", foreign.id))
        .acting_as(&user)
        .await
        .assert_not_found();
    app.delete(format!("/domains/{}", foreign.id))
        .acting_as(&user)
        .await
        .assert_not_found();

    let unchanged = Domain::find_or_fail(foreign.id).await?;
    assert_eq!(unchanged.dkim_selector, "google");

    Ok(())
}

#[laravel::test]
async fn adding_a_domain_scopes_it_links_mailboxes_and_audits(app: Application) -> laravel::Result<()> {
    let school_a = common::organization("School A").await?;
    let school_b = common::organization("School B").await?;
    let user = common::member(&school_a, Role::CampaignManager).await?;

    let ours = create!(Mailbox::factory() { organization_id: school_a.id, email: "hasnain@techmire.example" }).await?;
    let theirs = create!(Mailbox::factory() { organization_id: school_b.id, email: "other@techmire.example" }).await?;

    app.post("/domains")
        .acting_as(&user)
        .form([
            ("name", "TechMire.example"),
            ("dkim_selector", ""),
            ("daily_limit", "150"),
        ])
        .await
        .assert_redirect();

    let domain = Domain::query()
        .filter(Domain::name.eq("techmire.example"))
        .first_or_fail()
        .await?;
    assert_eq!(domain.organization_id, school_a.id);
    assert_eq!(domain.dkim_selector, "google");
    assert_eq!(domain.daily_limit, 150);
    assert_eq!(domain.spf_status, RecordStatus::Pending);

    assert_eq!(Mailbox::find_or_fail(ours.id).await?.domain_id, Some(domain.id));
    assert_eq!(Mailbox::find_or_fail(theirs.id).await?.domain_id, None);

    let audited = AuditLog::query()
        .filter(AuditLog::action.eq("domain.created") & AuditLog::subject_id.eq(domain.id))
        .exists()
        .await?;
    assert!(audited);

    Ok(())
}

#[laravel::test]
async fn invalid_domain_names_are_rejected(app: Application) -> laravel::Result<()> {
    let school_a = common::organization("School A").await?;
    let user = common::member(&school_a, Role::OrgAdmin).await?;

    for name in ["not a domain", "https://techmire.example", "techmire", "-bad.example"] {
        app.post("/domains")
            .from("/domains")
            .acting_as(&user)
            .form([("name", name)])
            .await
            .assert_redirect_back_with_errors(&["name"]);
    }

    assert_eq!(Domain::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn sales_reps_cannot_manage_domains(app: Application) -> laravel::Result<()> {
    let school_a = common::organization("School A").await?;
    let rep = common::member(&school_a, Role::SalesRep).await?;
    let domain = domain_in(school_a.id, "a.example").await?;

    app.get(format!("/domains/{}", domain.id))
        .acting_as(&rep)
        .await
        .assert_ok();
    app.post("/domains")
        .acting_as(&rep)
        .form([("name", "new.example")])
        .await
        .assert_forbidden();
    app.post(format!("/domains/{}/checks", domain.id))
        .acting_as(&rep)
        .await
        .assert_forbidden();
    app.delete(format!("/domains/{}", domain.id))
        .acting_as(&rep)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn a_dns_report_is_stored_with_its_recommendations(_app: Application) -> laravel::Result<()> {
    let school_a = common::organization("School A").await?;
    let mut domain = domain_in(school_a.id, "a.example").await?;

    let snapshot = Snapshot {
        root_txt: vec!["v=spf1 include:_spf.google.com ~all".into()],
        dmarc_txt: vec!["v=DMARC1; p=none".into()],
        ..Snapshot::default()
    };
    let report = dns::evaluate(&domain.name, &domain.dkim_selector, &snapshot);
    domains::apply_report(&mut domain, &report).await?;

    let stored = Domain::find_or_fail(domain.id).await?;
    assert_eq!(stored.spf_status, RecordStatus::Pass);
    assert_eq!(stored.dkim_status, RecordStatus::Fail);
    assert_eq!(stored.dmarc_status, RecordStatus::Warn);
    assert_eq!(stored.mx_status, RecordStatus::Fail);
    assert!(stored.checked_at.is_some());
    assert!(stored.verified_at.is_none());

    let recommendations = stored.recommendations.expect("recommendations");
    assert_eq!(recommendations.as_array().map(Vec::len), Some(3));
    assert_eq!(recommendations[0]["record"], "DKIM");

    Ok(())
}

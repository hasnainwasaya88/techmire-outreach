mod common;

use app::actions::imports::{self, guess_mapping, map_rows, validate_mapping};
use app::models::{
    Contact, ContactList, Duplicates, Import, ImportStatus, LawfulBasis, Role, SubscriberType, Suppression,
    SuppressionKind, SuppressionReason,
};
use app::support::spreadsheet::{self, Sheet};
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::json;

fn sheet(csv: &str) -> Sheet {
    spreadsheet::parse(csv.as_bytes(), "csv").expect("valid csv")
}

#[test]
fn csv_parsing_handles_bom_semicolons_and_blank_lines() {
    let parsed = sheet("\u{feff}Email;School\n\na@x.sch.uk;Oak Primary\n;\n");

    assert_eq!(parsed.headers, vec!["Email", "School"]);
    assert_eq!(
        parsed.rows,
        vec![vec!["a@x.sch.uk".to_owned(), "Oak Primary".to_owned()]]
    );
    assert!(spreadsheet::parse(b"Email\n", "csv").is_err());
}

#[test]
fn columns_are_guessed_from_common_headers() {
    let headers: Vec<String> = [
        "E-mail Address",
        "First Name",
        "Surname",
        "School Name",
        "Phase",
        "Notes",
        "Email",
    ]
    .map(String::from)
    .to_vec();

    assert_eq!(
        guess_mapping(&headers),
        vec![
            "email",
            "first_name",
            "last_name",
            "company",
            "industry",
            "custom",
            "custom"
        ]
    );
}

#[test]
fn a_mapping_needs_exactly_one_email_column() {
    let headers = vec!["A".to_owned(), "B".to_owned()];

    assert!(validate_mapping(&headers, &["first_name".into(), "".into()]).is_err());
    assert!(validate_mapping(&headers, &["email".into(), "email".into()]).is_err());
    assert!(validate_mapping(&headers, &["email".into(), "nonsense".into()]).is_err());
    assert!(validate_mapping(&headers, &["email".into()]).is_err());
    assert!(validate_mapping(&headers, &["email".into(), "custom".into()]).is_ok());
}

#[test]
fn rows_are_validated_one_by_one() {
    let parsed = sheet(
        "Email,Name,Trust,Tags\n\
         Head@Oak.sch.uk,Ann,Oak Trust,\"secondary, london\"\n\
         not-an-email,Bob,,\n\
         ,Cat,,\n\
         head@oak.sch.uk,Dup,,\n",
    );
    let rows = map_rows(
        &parsed,
        &["email".into(), "first_name".into(), "custom".into(), "tags".into()],
    );

    assert_eq!(rows[0].line, 2);
    assert!(rows[0].is_valid());
    assert_eq!(rows[0].email, "head@oak.sch.uk");
    assert_eq!(rows[0].custom.get("trust"), Some(&json!("Oak Trust")));
    assert_eq!(rows[0].tags, vec!["london", "secondary"]);

    assert!(rows[1].errors[0].starts_with("Email isn't valid"));
    assert_eq!(rows[2].errors, vec!["Email is missing."]);
    assert_eq!(rows[3].errors, vec!["Same email as line 2."]);
}

async fn upload(app: &Application, user: &app::models::User, csv: &str, duplicates: &str) -> Import {
    app.post("/imports")
        .acting_as(user)
        .attach("file", Attachment::from_data(csv.as_bytes().to_vec(), "schools.csv"))
        .form([
            ("source", "GIAS export"),
            ("lawful_basis", "legitimate_interest"),
            ("subscriber_type", "corporate"),
            ("duplicates", duplicates),
            ("new_list", "Spring term"),
            ("tags", "gias"),
        ])
        .await
        .assert_redirect();

    Import::query()
        .order_by(Import::id.desc())
        .first()
        .await
        .unwrap()
        .expect("import")
}

#[laravel::test]
async fn an_import_goes_from_upload_to_preview_to_contacts(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let school = common::organization("Techmire").await?;
    let user = common::member(&school, Role::OrgAdmin).await?;

    let import = upload(
        &app,
        &user,
        "Email,First Name,School,Phase\nhead@oak.sch.uk,Ann,Oak Primary,Primary\nbad,Bob,,\n",
        "skip",
    )
    .await;
    assert_eq!(import.status, ImportStatus::Uploaded);
    assert_eq!(import.organization_id, school.id);

    app.get(format!("/imports/{}", import.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("Imports/Show")
        .equals("mapping", json!(["email", "first_name", "company", "industry"]));

    app.put(format!("/imports/{}", import.id))
        .acting_as(&user)
        .json(json!({ "mapping": ["email", "first_name", "company", "industry"] }))
        .await
        .assert_redirect();

    app.get(format!("/imports/{}", import.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("preview.totals.create", 1)
        .equals("preview.totals.invalid", 1)
        .equals("preview.rows.1.outcome", "error");

    assert_eq!(Contact::query().count().await?, 0, "the preview writes nothing");

    app.post(format!("/imports/{}/confirmation", import.id))
        .acting_as(&user)
        .await
        .assert_redirect();

    let contact = Contact::first_where(Contact::email.eq("head@oak.sch.uk"))
        .await?
        .expect("imported");
    assert_eq!(contact.organization_id, school.id);
    assert_eq!(contact.company.as_deref(), Some("Oak Primary"));
    assert_eq!(contact.industry.as_deref(), Some("Primary"));
    assert_eq!(contact.source.as_deref(), Some("GIAS export"));
    assert_eq!(contact.lawful_basis, LawfulBasis::LegitimateInterest);
    assert_eq!(contact.subscriber_type, SubscriberType::Corporate);
    assert_eq!(contact.tags().count().await?, 1);
    assert_eq!(contact.lists().get().await?[0].name, "Spring term");

    let finished = Import::find_or_fail(import.id).await?;
    assert_eq!(finished.status, ImportStatus::Completed);
    assert_eq!((finished.created_count, finished.invalid_rows), (1, 1));

    Ok(())
}

#[laravel::test]
async fn an_import_requires_source_lawful_basis_and_subscriber_type(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let school = common::organization("Techmire").await?;
    let user = common::member(&school, Role::OrgAdmin).await?;

    app.post("/imports")
        .acting_as(&user)
        .attach("file", Attachment::from_data(b"Email\na@b.sch.uk\n".to_vec(), "a.csv"))
        .from("/imports/create")
        .await
        .assert_redirect_back_with_errors(&["source", "lawful_basis", "subscriber_type"]);

    Ok(())
}

async fn import_in(organization_id: u64, duplicates: Duplicates, csv: &str) -> laravel::Result<Import> {
    let path = format!("imports/{}.csv", laravel::str::random(12));
    storage::put(&path, csv.to_owned()).await?;
    let headers = sheet(csv).headers;

    create!(Import {
        organization_id,
        file_name: "contacts.csv",
        path,
        source: "Test",
        lawful_basis: LawfulBasis::LegitimateInterest,
        subscriber_type: SubscriberType::Corporate,
        duplicates,
        mapping: Some(json!(guess_mapping(&headers))),
        status: ImportStatus::Previewed,
    })
    .await
}

async fn run(import: &mut Import) -> laravel::Result<imports::Totals> {
    let parsed = imports::load_sheet(import).await?;
    let rows = map_rows(&parsed, &imports::mapping_of(import));
    imports::run(import, &rows, None).await
}

#[laravel::test]
async fn existing_contacts_are_matched_by_email_and_skipped_or_updated(_app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let school = common::organization("Techmire").await?;
    create!(Contact::factory() {
        organization_id: school.id,
        email: "head@oak.sch.uk",
        first_name: "Original",
        company: None::<String>,
    })
    .await?;

    let csv = "Email,First Name,School\nHEAD@oak.sch.uk,Changed,Oak Primary\nnew@elm.sch.uk,New,Elm\n";

    let mut skip = import_in(school.id, Duplicates::Skip, csv).await?;
    let totals = run(&mut skip).await?;
    assert_eq!((totals.create, totals.skip, totals.update), (1, 1, 0));
    let kept = Contact::first_where(Contact::email.eq("head@oak.sch.uk"))
        .await?
        .expect("contact");
    assert_eq!(kept.first_name.as_deref(), Some("Original"));

    let mut update = import_in(school.id, Duplicates::Update, csv).await?;
    let totals = run(&mut update).await?;
    assert_eq!((totals.create, totals.skip, totals.update), (0, 0, 2));
    let updated = Contact::first_where(Contact::email.eq("head@oak.sch.uk"))
        .await?
        .expect("contact");
    assert_eq!(updated.first_name.as_deref(), Some("Changed"));
    assert_eq!(updated.company.as_deref(), Some("Oak Primary"));

    assert_eq!(Contact::query().count().await?, 2, "no duplicates were created");

    Ok(())
}

#[laravel::test]
async fn dedupe_is_per_organization(_app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let school_a = common::organization("School A").await?;
    let school_b = common::organization("School B").await?;
    create!(Contact::factory() { organization_id: school_b.id, email: "head@oak.sch.uk" }).await?;

    let mut import = import_in(school_a.id, Duplicates::Skip, "Email\nhead@oak.sch.uk\n").await?;
    let totals = run(&mut import).await?;

    assert_eq!(totals.create, 1);
    assert_eq!(
        Contact::query()
            .filter(Contact::organization_id.eq(school_a.id))
            .count()
            .await?,
        1
    );

    Ok(())
}

#[laravel::test]
async fn suppressed_addresses_and_domains_are_never_imported(_app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let school = common::organization("Techmire").await?;
    for (kind, value) in [
        (SuppressionKind::Email, "gone@oak.sch.uk"),
        (SuppressionKind::Domain, "elm.sch.uk"),
    ] {
        create!(Suppression {
            organization_id: school.id,
            kind,
            value,
            reason: SuppressionReason::Unsubscribed,
        })
        .await?;
    }

    let mut import = import_in(
        school.id,
        Duplicates::Skip,
        "Email\ngone@oak.sch.uk\nanyone@elm.sch.uk\nok@ash.sch.uk\n",
    )
    .await?;
    let totals = run(&mut import).await?;

    assert_eq!((totals.suppressed, totals.create), (2, 1));
    assert_eq!(
        Contact::query().pluck(Contact::email).await?,
        vec!["ok@ash.sch.uk".to_owned()]
    );

    Ok(())
}

#[laravel::test]
async fn another_organizations_import_and_lists_are_not_found(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let school_a = common::organization("School A").await?;
    let school_b = common::organization("School B").await?;
    let user = common::member(&school_a, Role::OrgAdmin).await?;
    let import = import_in(school_b.id, Duplicates::Skip, "Email\na@b.sch.uk\n").await?;
    let list = create!(ContactList {
        organization_id: school_b.id,
        name: "Theirs"
    })
    .await?;

    app.get(format!("/imports/{}", import.id))
        .acting_as(&user)
        .await
        .assert_not_found();
    app.put(format!("/imports/{}", import.id))
        .acting_as(&user)
        .json(json!({ "mapping": ["email"] }))
        .await
        .assert_not_found();
    app.post(format!("/imports/{}/confirmation", import.id))
        .acting_as(&user)
        .await
        .assert_not_found();
    app.delete(format!("/lists/{}", list.id))
        .acting_as(&user)
        .await
        .assert_not_found();

    assert_eq!(Contact::query().count().await?, 0);
    assert!(ContactList::find(list.id).await?.is_some());

    Ok(())
}

#[laravel::test]
async fn a_new_list_named_on_upload_holds_the_imported_contacts(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    let school = common::organization("Techmire").await?;
    let user = common::member(&school, Role::OrgAdmin).await?;

    app.post("/imports")
        .acting_as(&user)
        .attach(
            "file",
            Attachment::from_data(
                b"Email,First Name\nhead@oak.sch.uk,Ann\nbursar@elm.sch.uk,Bea\n".to_vec(),
                "leads.csv",
            ),
        )
        .form([
            ("source", "Hassan's research"),
            ("lawful_basis", "legitimate_interest"),
            ("subscriber_type", "corporate"),
            ("duplicates", "skip"),
            ("contact_list_id", ""),
            ("new_list", "Hassan – Independent A-L"),
            ("tags", "hassan"),
        ])
        .await
        .assert_redirect();

    let import = Import::query()
        .order_by(Import::id.desc())
        .first()
        .await?
        .expect("import");
    let list = ContactList::find(import.contact_list_id.expect("list chosen"))
        .await?
        .expect("list");
    assert_eq!(list.name, "Hassan – Independent A-L");
    assert_eq!(list.organization_id, school.id);

    app.put(format!("/imports/{}", import.id))
        .acting_as(&user)
        .json(json!({ "mapping": ["email", "first_name"] }))
        .await
        .assert_redirect();
    app.post(format!("/imports/{}/confirmation", import.id))
        .acting_as(&user)
        .await
        .assert_redirect();

    let contacts = Contact::query()
        .filter(Contact::organization_id.eq(school.id))
        .get()
        .await?;
    assert_eq!(contacts.len(), 2);
    for contact in contacts {
        assert_eq!(contact.lists().get().await?[0].id, list.id);
    }

    Ok(())
}

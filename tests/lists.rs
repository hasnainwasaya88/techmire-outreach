mod common;

use app::models::{Contact, ContactList, Role, Tag};
use laravel::db::{self, values};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

async fn contacts_in(organization_id: u64, count: usize, prefix: &str) -> laravel::Result<Vec<Contact>> {
    let mut contacts = Vec::new();
    for n in 0..count {
        let email = format!("{prefix}{n}@school.sch.uk");
        contacts.push(create!(Contact::factory() { organization_id, email }).await?);
    }
    Ok(contacts)
}

async fn tag(organization_id: u64, name: &str, contacts: &[Contact]) -> laravel::Result<Tag> {
    let tag = create!(Tag { organization_id, name }).await?;
    for contact in contacts {
        db::table("contact_tag")
            .insert(values! { contact_id: contact.id, tag_id: tag.id })
            .await?;
    }
    Ok(tag)
}

#[laravel::test]
async fn saving_a_filter_as_a_list_takes_every_page_and_accepts_a_tag_name(app: Application) -> laravel::Result<()> {
    let school = common::organization("Techmire").await?;
    let user = common::member(&school, Role::OrgAdmin).await?;
    let tagged = contacts_in(school.id, 60, "lead").await?;
    contacts_in(school.id, 3, "other").await?;
    tag(school.id, "hassan", &tagged).await?;

    app.get("/contacts?tag=hassan")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("contacts.total", 60);

    app.post("/lists")
        .acting_as(&user)
        .from("/contacts?tag=hassan")
        .json(json!({ "name": "Hassan – Independent A-L", "filters": { "tag": "hassan" } }))
        .await
        .assert_redirect();

    let list = ContactList::first_where(ContactList::name.eq("Hassan – Independent A-L"))
        .await?
        .expect("list");
    assert_eq!(list.organization_id, school.id);
    assert_eq!(list.contacts().count().await?, 60);

    Ok(())
}

#[laravel::test]
async fn ticked_contacts_can_go_into_a_new_or_existing_list(app: Application) -> laravel::Result<()> {
    let school = common::organization("Techmire").await?;
    let other = common::organization("Other school").await?;
    let user = common::member(&school, Role::OrgAdmin).await?;
    let mine = contacts_in(school.id, 3, "mine").await?;
    let theirs = contacts_in(other.id, 1, "theirs").await?;

    app.post("/lists")
        .acting_as(&user)
        .from("/contacts")
        .json(json!({ "name": "Ticked", "contact_ids": [mine[0].id, theirs[0].id] }))
        .await
        .assert_redirect();
    let list = ContactList::first_where(ContactList::name.eq("Ticked"))
        .await?
        .expect("list");
    assert_eq!(
        list.contacts().count().await?,
        1,
        "another organization's contact is ignored"
    );

    app.post(format!("/lists/{}/contacts", list.id))
        .acting_as(&user)
        .from("/contacts")
        .json(json!({ "contact_ids": [mine[1].id, mine[2].id, mine[0].id] }))
        .await
        .assert_redirect();
    assert_eq!(list.contacts().count().await?, 3);

    let their_list = create!(ContactList {
        organization_id: other.id,
        name: "Theirs"
    })
    .await?;
    app.post(format!("/lists/{}/contacts", their_list.id))
        .acting_as(&user)
        .json(json!({ "contact_ids": [mine[0].id] }))
        .await
        .assert_not_found();
    assert_eq!(their_list.contacts().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn an_analyst_cannot_change_lists(app: Application) -> laravel::Result<()> {
    let school = common::organization("Techmire").await?;
    let analyst = common::member(&school, Role::Analyst).await?;
    let contacts = contacts_in(school.id, 1, "a").await?;
    let list = create!(ContactList {
        organization_id: school.id,
        name: "Spring"
    })
    .await?;

    app.post(format!("/lists/{}/contacts", list.id))
        .acting_as(&analyst)
        .json(json!({ "contact_ids": [contacts[0].id] }))
        .await
        .assert_forbidden();

    Ok(())
}

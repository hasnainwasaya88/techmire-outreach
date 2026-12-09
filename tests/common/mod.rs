#![allow(dead_code)]

use app::actions::onboarding;
use app::models::{Membership, Organization, Role, User};
use laravel::model::{create, update};

pub async fn organization(name: &str) -> laravel::Result<Organization> {
    onboarding::create_organization(name).await
}

pub async fn member(organization: &Organization, role: Role) -> laravel::Result<User> {
    let mut user = User::factory().create().await?;

    create!(Membership {
        organization,
        user: &user,
        role
    })
    .await?;

    update!(user {
        current_organization_id: organization.id
    })
    .await?;

    Ok(user)
}

use laravel::db::seeder;
use laravel::model::{create, update};

use crate::actions::onboarding;
use crate::models::{Membership, Role, User};

#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    let organization = onboarding::create_organization("Techmire Solutions").await?;

    let mut user = create!(User::factory() {
        name: "Test User",
        email: "test@example.com",
    })
    .await?;

    create!(Membership {
        organization: &organization,
        user: &user,
        role: Role::OrgAdmin,
    })
    .await?;

    update!(user {
        current_organization_id: organization.id
    })
    .await?;

    Ok(())
}

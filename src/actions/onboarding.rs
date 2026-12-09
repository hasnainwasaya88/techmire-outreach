use laravel::db;
use laravel::hash::Password;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::str;

use crate::models::{Ability, Membership, Organization, Role, RolePermission, User, Workspace};

pub struct SignUp<'a> {
    pub name: &'a str,
    pub email: &'a str,
    pub password: &'a Password,
    pub organization: &'a str,
}

/// Creates the user with their own organization, default workspace and org_admin membership...
pub async fn register(sign_up: SignUp<'_>) -> laravel::Result<User> {
    db::transaction(async |_tx| {
        let mut user = create!(User {
            name: sign_up.name,
            email: sign_up.email,
            password: sign_up.password,
        })
        .await?;

        let organization = create_organization(sign_up.organization).await?;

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

        Ok(user)
    })
    .await
}

pub async fn create_organization(name: &str) -> laravel::Result<Organization> {
    let slug = format!("{}-{}", name.slug(), str::random(6).to_lowercase());

    let organization = create!(Organization { name, slug }).await?;

    create!(Workspace {
        organization: &organization,
        name: "Default",
        is_default: true,
    })
    .await?;

    grant_default_permissions(&organization).await?;

    Ok(organization)
}

pub async fn grant_default_permissions(organization: &Organization) -> laravel::Result<()> {
    for role in Role::ALL {
        for &ability in Ability::defaults_for(role) {
            create!(RolePermission {
                organization_id: organization.id,
                role,
                ability,
            })
            .await?;
        }
    }

    Ok(())
}

use laravel::auth::Access;
use laravel::prelude::*;

use crate::models::{Ability, Membership, Role, RolePermission, User};

/// A record that belongs to exactly one organization.
pub trait TenantOwned {
    fn tenant_id(&self) -> u64;
}

/// The organization the user is working in, or a `403` when they have none.
pub fn organization_id(user: &User) -> laravel::Result<u64> {
    user.current_organization_id.or_abort(403)
}

pub async fn membership(user: &User) -> laravel::Result<Option<Membership>> {
    let Some(organization_id) = user.current_organization_id else {
        return Ok(None);
    };

    Membership::query()
        .filter(Membership::organization_id.eq(organization_id) & Membership::user_id.eq(user.id))
        .first()
        .await
}

pub async fn role(user: &User) -> laravel::Result<Option<Role>> {
    Ok(membership(user).await?.map(|membership| membership.role))
}

pub async fn allows(user: &User, ability: Ability) -> laravel::Result<bool> {
    let Some(membership) = membership(user).await? else {
        return Ok(false);
    };

    if membership.role == Role::SuperAdmin {
        return Ok(true);
    }

    RolePermission::query()
        .filter(
            RolePermission::organization_id.eq(membership.organization_id)
                & RolePermission::role.eq(membership.role)
                & RolePermission::ability.eq(ability),
        )
        .exists()
        .await
}

/// Records from another organization are reported as missing, never as forbidden...
pub fn same_organization(user: &User, record: &impl TenantOwned) -> Access {
    if user.current_organization_id == Some(record.tenant_id()) {
        Access::allow()
    } else {
        Access::deny_as_not_found()
    }
}

pub async fn access(user: &User, ability: Ability) -> laravel::Result<Access> {
    Ok(if allows(user, ability).await? { Access::allow() } else { Access::deny("You do not have permission to do that.") })
}

pub async fn access_to(
    user: &User,
    record: &impl TenantOwned,
    ability: Ability,
) -> laravel::Result<Access> {
    let scoped = same_organization(user, record);

    if !scoped.allowed() {
        return Ok(scoped);
    }

    access(user, ability).await
}

pub async fn abilities(user: &User) -> laravel::Result<Vec<Ability>> {
    let Some(membership) = membership(user).await? else {
        return Ok(Vec::new());
    };

    if membership.role == Role::SuperAdmin {
        return Ok(Ability::ALL.to_vec());
    }

    RolePermission::query()
        .filter(
            RolePermission::organization_id.eq(membership.organization_id)
                & RolePermission::role.eq(membership.role),
        )
        .pluck(RolePermission::ability)
        .await
}

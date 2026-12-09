use laravel::auth::{Access, policy};
use laravel::db::Condition;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{Ability, Organization, User};
use crate::support::tenancy::{self, TenantOwned};

#[model]
pub struct Contact {
    pub id: u64,
    pub organization_id: u64,
    pub contact_list_id: Option<u64>,
    pub email: String,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub company: Option<String>,
    pub job_title: Option<String>,
    #[default]
    pub status: String,
    pub custom_fields: Option<serde_json::Value>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub organization: BelongsTo<Organization>,
}

impl Contact {
    pub fn in_organization(organization_id: u64) -> Condition {
        Contact::organization_id.eq(organization_id)
    }
}

impl TenantOwned for Contact {
    fn tenant_id(&self) -> u64 {
        self.organization_id
    }
}

pub struct ContactPolicy;

#[policy]
impl ContactPolicy {
    pub fn view(user: &User, contact: &Contact) -> Access {
        tenancy::same_organization(user, contact)
    }

    pub async fn create(user: &User) -> laravel::Result<Access> {
        tenancy::access(user, Ability::ContactImport).await
    }

    pub async fn update(user: &User, contact: &Contact) -> laravel::Result<Access> {
        tenancy::access_to(user, contact, Ability::ContactImport).await
    }

    pub async fn delete(user: &User, contact: &Contact) -> laravel::Result<Access> {
        tenancy::access_to(user, contact, Ability::ContactDelete).await
    }
}

#[factory(Contact)]
pub struct ContactFactory;

impl ContactFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Contact> {
        create!(Contact {
            organization: Organization::factory(),
            email: fake.unique().email(),
            first_name: fake.first_name(),
            last_name: fake.last_name(),
            company: fake.company(),
        })
    }
}

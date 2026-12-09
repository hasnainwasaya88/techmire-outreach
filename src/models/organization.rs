use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

#[model]
pub struct Organization {
    pub id: u64,
    pub name: String,
    pub slug: String,
    /// Contacts with no activity for this many months are deleted by the retention job.
    #[default]
    pub retention_months: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct Workspace {
    pub id: u64,
    pub organization_id: u64,
    pub name: String,
    #[default]
    pub is_default: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub organization: BelongsTo<Organization>,
}

#[factory(Organization)]
pub struct OrganizationFactory;

impl OrganizationFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Organization> {
        create!(Organization {
            name: fake.company(),
            slug: fake.unique().slug(),
        })
    }
}

pub struct OrganizationSettingsPolicy;

#[laravel::auth::policy]
impl OrganizationSettingsPolicy {
    pub async fn update(user: &crate::models::User) -> laravel::Result<laravel::auth::Access> {
        crate::support::tenancy::access(user, crate::models::Ability::SettingsManage).await
    }
}

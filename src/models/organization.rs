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
    /// Shown in every email's footer with the postal address (PECR / UK GDPR sender identity).
    pub sender_name: Option<String>,
    pub postal_address: Option<String>,
    #[default]
    pub daily_send_limit: i32,
    /// Set by the emergency stop: nothing is sent for the organization until it's cleared.
    pub sending_paused_at: Option<Timestamp>,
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

use laravel::model::model;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::Role;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
pub enum Ability {
    #[serde(rename = "mailbox.connect")]
    MailboxConnect,
    #[serde(rename = "mailbox.manage")]
    MailboxManage,
    #[serde(rename = "domain.manage")]
    DomainManage,
    #[serde(rename = "contact.import")]
    ContactImport,
    #[serde(rename = "contact.export")]
    ContactExport,
    #[serde(rename = "contact.delete")]
    ContactDelete,
    #[serde(rename = "campaign.create")]
    CampaignCreate,
    #[serde(rename = "campaign.launch")]
    CampaignLaunch,
    #[serde(rename = "inbox.reply")]
    InboxReply,
    #[serde(rename = "suppression.manage")]
    SuppressionManage,
    #[serde(rename = "settings.manage")]
    SettingsManage,
    #[serde(rename = "user.manage")]
    UserManage,
    #[serde(rename = "audit.view")]
    AuditView,
}

impl Ability {
    pub const ALL: [Ability; 13] = [
        Ability::MailboxConnect,
        Ability::MailboxManage,
        Ability::DomainManage,
        Ability::ContactImport,
        Ability::ContactExport,
        Ability::ContactDelete,
        Ability::CampaignCreate,
        Ability::CampaignLaunch,
        Ability::InboxReply,
        Ability::SuppressionManage,
        Ability::SettingsManage,
        Ability::UserManage,
        Ability::AuditView,
    ];

    pub fn defaults_for(role: Role) -> &'static [Ability] {
        use Ability::*;

        match role {
            Role::SuperAdmin | Role::OrgAdmin => &Self::ALL,
            Role::CampaignManager => &[
                MailboxConnect,
                MailboxManage,
                DomainManage,
                ContactImport,
                ContactExport,
                CampaignCreate,
                CampaignLaunch,
                InboxReply,
                SuppressionManage,
            ],
            Role::SalesRep => &[ContactImport, InboxReply],
            Role::Analyst => &[ContactExport, AuditView],
        }
    }
}

#[model]
pub struct RolePermission {
    pub id: u64,
    pub organization_id: u64,
    pub role: Role,
    pub ability: Ability,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

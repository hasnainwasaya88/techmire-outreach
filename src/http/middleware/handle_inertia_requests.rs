use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use serde_json::json;

use crate::models::{Conversation, DailySummary, Organization, User};
use crate::support::tenancy;

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let user: Option<User> = request.user().await?;

        let auth = match &user {
            Some(user) => {
                let organization = match user.current_organization_id {
                    Some(id) => Organization::find(id).await?,
                    None => None,
                };

                let inbox_unread = match user.current_organization_id {
                    Some(id) => {
                        Conversation::query()
                            .filter(
                                Conversation::in_organization(id)
                                    & Conversation::with_replies()
                                    & Conversation::is_unread.eq(true),
                            )
                            .count()
                            .await?
                    }
                    None => 0,
                };

                let summary_unseen = match user.current_organization_id {
                    Some(id) => {
                        DailySummary::query()
                            .filter(
                                DailySummary::organization_id.eq(id)
                                    & DailySummary::user_id.eq(user.id)
                                    & DailySummary::seen_at.is_null(),
                            )
                            .count()
                            .await?
                    }
                    None => 0,
                };

                json!({
                    "user": { "id": user.id, "name": user.name, "email": user.email },
                    "inbox_unread": inbox_unread,
                    "summary_unseen": summary_unseen,
                    "organization": organization.map(|org| json!({ "id": org.id, "name": org.name })),
                    "role": tenancy::role(user).await?,
                    "abilities": tenancy::abilities(user).await?,
                })
            }
            None => json!({ "user": null }),
        };

        Ok(props! {
            name => laravel::config().app.name.clone(),
            auth => auth,
            status => request.session().ok().and_then(|session| session.get::<String>("status")),
            error => request.session().ok().and_then(|session| session.get::<String>("error")),
        })
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }

    fn configure(&self, config: inertia::Config) -> inertia::Config {
        config.encrypt_history(true)
    }
}

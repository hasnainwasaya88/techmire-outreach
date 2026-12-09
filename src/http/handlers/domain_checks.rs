use laravel::prelude::*;
use serde_json::json;

use crate::actions::audit::{self, Entry};
use crate::actions::domains;
use crate::models::{Domain, DomainPolicy, User};

/// Re-runs the domain's SPF, DKIM, DMARC and MX checks.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    mut domain: Domain,
    request: Request,
) -> laravel::Result<Redirect> {
    user.authorize(DomainPolicy::update, &domain).await?;

    let report = match domains::check(&mut domain).await {
        Ok(report) => report,
        Err(error) => {
            return Ok(Redirect::back().with("error", format!("The DNS check couldn't finish: {error}")));
        }
    };

    audit::record(
        &request,
        Entry::new("domain.checked", &user)
            .on("domain", domain.id)
            .changes(json!({
                "spf": report.spf.status,
                "dkim": report.dkim.status,
                "dmarc": report.dmarc.status,
                "mx": report.mx.status,
            })),
    )
    .await?;

    let status = if report.verified() {
        "DNS checked: this domain is ready to send from."
    } else {
        "DNS checked: some records need fixing. See the recommendations below."
    };

    Ok(Redirect::back().with("status", status))
}

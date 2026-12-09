use laravel::model::update;
use laravel::time::Timestamp;
use serde_json::json;

use crate::models::{Domain, Mailbox, RecordStatus};
use crate::support::dns::{self, Report};

/// Looks up the domain's DNS and stores what it found.
pub async fn check(domain: &mut Domain) -> laravel::Result<Report> {
    let snapshot = dns::lookup(&domain.name, &domain.dkim_selector).await?;
    let report = dns::evaluate(&domain.name, &domain.dkim_selector, &snapshot);

    apply_report(domain, &report).await?;

    Ok(report)
}

pub async fn apply_report(domain: &mut Domain, report: &Report) -> laravel::Result<()> {
    let verified_at: Option<Timestamp> = match (report.verified(), domain.verified_at) {
        (true, Some(since)) => Some(since),
        (true, None) => Some(laravel::now().timestamp()),
        (false, _) => None,
    };

    update!(domain {
        spf_status: RecordStatus::from(report.spf.status),
        dkim_status: RecordStatus::from(report.dkim.status),
        dmarc_status: RecordStatus::from(report.dmarc.status),
        mx_status: RecordStatus::from(report.mx.status),
        spf_record: report.spf.record.clone(),
        dkim_record: report.dkim.record.clone(),
        dmarc_record: report.dmarc.record.clone(),
        mx_records: json!(report.mx_hosts),
        recommendations: json!(report.recommendations()),
        checked_at: laravel::now(),
        verified_at,
    })
    .await
}

/// Links the organization's mailboxes on this domain that aren't linked yet.
pub async fn attach_mailboxes(domain: &Domain) -> laravel::Result<u64> {
    update!(Mailbox::query().filter(
        Mailbox::in_organization(domain.organization_id)
            & Mailbox::domain_id.is_null()
            & Mailbox::email.ends_with(format!("@{}", domain.name)),
    ) {
        domain_id: domain.id,
    })
    .await
}

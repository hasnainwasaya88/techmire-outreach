//! Results from an outside email checker (Email Awesome, ZeroBounce, NeverBounce,
//! MillionVerifier...) applied to existing contacts. Never creates contacts.

use std::collections::HashMap;

use laravel::model::update;
use serde::Serialize;

use crate::models::{Contact, VerificationStatus};
use crate::support::spreadsheet::Sheet;

const EMAIL_HEADERS: [&str; 6] = [
    "email",
    "email address",
    "email_address",
    "e-mail",
    "emailaddress",
    "address",
];
const RESULT_HEADERS: [&str; 9] = [
    "validation result",
    "result",
    "status",
    "zb status",
    "verification_status",
    "verification status",
    "quality",
    "validation_result",
    "email status",
];
const REASON_HEADERS: [&str; 7] = [
    "reason",
    "sub_status",
    "zb sub status",
    "sub status",
    "validation details",
    "details",
    "result_reason",
];

/// The column whose header matches one of `names` (case and spacing ignored), or the one the
/// user typed.
pub fn find_column(headers: &[String], chosen: Option<&str>, names: &[&str]) -> Option<usize> {
    let normal = |text: &str| text.trim().to_lowercase();
    if let Some(chosen) = chosen.map(normal).filter(|chosen| !chosen.is_empty()) {
        return headers.iter().position(|header| normal(header) == chosen);
    }
    names
        .iter()
        .find_map(|name| headers.iter().position(|header| normal(header) == *name))
}

pub fn email_column(headers: &[String], chosen: Option<&str>) -> Option<usize> {
    find_column(headers, chosen, &EMAIL_HEADERS)
}

pub fn result_column(headers: &[String], chosen: Option<&str>) -> Option<usize> {
    find_column(headers, chosen, &RESULT_HEADERS)
}

/// A checker's verdict as one of ours. `None` for a value we don't recognise.
pub fn classify(value: &str) -> Option<VerificationStatus> {
    let value = value.trim().to_lowercase().replace([' ', '-'], "_");
    match value.as_str() {
        "valid" | "deliverable" | "ok" | "good" | "safe" | "verified" => Some(VerificationStatus::Valid),
        "invalid" | "undeliverable" | "bad" | "do_not_mail" | "spamtrap" | "spam_trap" | "abuse" | "disposable"
        | "toxic" => Some(VerificationStatus::Invalid),
        "catch_all" | "catchall" | "accept_all" | "acceptall" | "unknown" | "risky" | "unverifiable" => {
            Some(VerificationStatus::Risky)
        }
        _ => None,
    }
}

#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Summary {
    pub rows: usize,
    pub matched: usize,
    pub valid: usize,
    pub invalid: usize,
    pub risky: usize,
    pub not_found: usize,
    pub unrecognised: usize,
}

/// Applies each row's verdict to the organization's contact with that address. `label` names the
/// checker and date, e.g. "Email Awesome, 15 Dec", and is saved with the verdict.
pub async fn apply(
    organization_id: u64,
    sheet: &Sheet,
    email: usize,
    result: usize,
    label: &str,
) -> laravel::Result<Summary> {
    let reason = find_column(&sheet.headers, None, &REASON_HEADERS);
    let mut summary = Summary {
        rows: sheet.rows.len(),
        ..Summary::default()
    };

    // Address -> (verdict, the checker's words). A later row for the same address wins.
    let mut verdicts: HashMap<String, (VerificationStatus, String)> = HashMap::new();
    for row in &sheet.rows {
        let address = row
            .get(email)
            .map(|cell| cell.trim().to_lowercase())
            .unwrap_or_default();
        let raw = row.get(result).map(|cell| cell.trim()).unwrap_or_default();
        if address.is_empty() {
            continue;
        }
        let Some(status) = classify(raw) else {
            summary.unrecognised += 1;
            continue;
        };
        let detail = reason
            .and_then(|index| row.get(index))
            .map(|cell| cell.trim())
            .filter(|cell| !cell.is_empty() && !cell.eq_ignore_ascii_case(raw));
        let words = match detail {
            Some(detail) => format!("{label}: {raw} ({detail})"),
            None => format!("{label}: {raw}"),
        };
        verdicts.insert(address, (status, words));
    }

    let addresses: Vec<String> = verdicts.keys().cloned().collect();
    let mut found = 0usize;
    for chunk in addresses.chunks(500) {
        let contacts = Contact::query()
            .filter(Contact::in_organization(organization_id) & Contact::email.is_in(chunk.to_vec()))
            .get()
            .await?;
        for mut contact in contacts {
            let Some((status, words)) = verdicts.get(&contact.email.trim().to_lowercase()) else {
                continue;
            };
            found += 1;
            match status {
                VerificationStatus::Valid => summary.valid += 1,
                VerificationStatus::Invalid => summary.invalid += 1,
                VerificationStatus::Risky => summary.risky += 1,
                VerificationStatus::Unverified => {}
            }
            update!(contact {
                verification_status: *status,
                verification_reason: Some(words.chars().take(250).collect::<String>()),
                verified_at: Some(laravel::now().timestamp()),
            })
            .await?;
        }
    }
    summary.matched = found;
    summary.not_found = verdicts.len().saturating_sub(found);
    Ok(summary)
}

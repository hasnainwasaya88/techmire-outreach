//! Email address checks that need no mail server conversation: syntax, then whether the
//! domain exists and accepts mail (MX, or an address record as the RFC 5321 fallback).

use std::collections::HashMap;

use hickory_resolver::TokioResolver;
use hickory_resolver::proto::rr::{RData, RecordType};

use crate::models::VerificationStatus;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DomainMail {
    /// The domain publishes MX records.
    Mx,
    /// The domain says it never accepts mail (`MX 0 .`, RFC 7505).
    NullMx,
    /// No MX, but an A/AAAA record, which senders fall back to.
    AddressOnly,
    /// The domain doesn't exist or has neither MX nor address records.
    Missing,
    /// The lookup failed (timeout, SERVFAIL), so nothing can be concluded.
    Unknown,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Outcome {
    pub status: VerificationStatus,
    pub reason: Option<String>,
}

impl Outcome {
    fn new(status: VerificationStatus, reason: impl Into<Option<String>>) -> Self {
        Self {
            status,
            reason: reason.into(),
        }
    }
}

pub fn check_syntax(email: &str) -> Result<(), &'static str> {
    if email.len() > 254 {
        return Err("Address is longer than 254 characters.");
    }

    let Some((local, domain)) = email.rsplit_once('@') else {
        return Err("Address has no @.");
    };

    if local.is_empty() || local.len() > 64 {
        return Err("The part before @ must be 1 to 64 characters.");
    }
    if local.starts_with('.') || local.ends_with('.') || local.contains("..") {
        return Err("The part before @ has a misplaced dot.");
    }
    if !local
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "!#$%&'*+-/=?^_`{|}~.".contains(c))
    {
        return Err("The part before @ has characters mail servers reject.");
    }

    let labels: Vec<&str> = domain.split('.').collect();

    if labels.len() < 2 {
        return Err("The domain has no dot.");
    }
    if labels.iter().any(|label| {
        label.is_empty()
            || label.len() > 63
            || label.starts_with('-')
            || label.ends_with('-')
            || !label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    }) {
        return Err("The domain isn't a valid host name.");
    }
    if labels
        .last()
        .is_some_and(|tld| tld.len() < 2 || tld.chars().all(|c| c.is_ascii_digit()))
    {
        return Err("The domain has no valid top-level domain.");
    }

    Ok(())
}

pub fn evaluate(email: &str, domain: Option<DomainMail>) -> Outcome {
    if let Err(reason) = check_syntax(email) {
        return Outcome::new(VerificationStatus::Invalid, reason.to_owned());
    }

    match domain {
        Some(DomainMail::Mx) => Outcome::new(VerificationStatus::Valid, None),
        Some(DomainMail::NullMx) => Outcome::new(
            VerificationStatus::Invalid,
            "The domain publishes a null MX: it never accepts mail.".to_owned(),
        ),
        Some(DomainMail::AddressOnly) => Outcome::new(
            VerificationStatus::Risky,
            "The domain has no MX record; delivery relies on its web server address.".to_owned(),
        ),
        Some(DomainMail::Missing) => Outcome::new(
            VerificationStatus::Invalid,
            "The domain doesn't exist or can't receive mail.".to_owned(),
        ),
        Some(DomainMail::Unknown) | None => Outcome::new(
            VerificationStatus::Risky,
            "The domain's DNS didn't answer; try again later.".to_owned(),
        ),
    }
}

/// Verifies many addresses, looking each domain up once.
pub struct Verifier {
    resolver: Option<TokioResolver>,
    domains: HashMap<String, DomainMail>,
}

impl Verifier {
    pub fn new() -> Self {
        let resolver = TokioResolver::builder_tokio()
            .ok()
            .and_then(|builder| builder.build().ok());

        Self {
            resolver,
            domains: HashMap::new(),
        }
    }

    pub async fn verify(&mut self, email: &str) -> Outcome {
        let email = email.trim().to_lowercase();

        if check_syntax(&email).is_err() {
            return evaluate(&email, None);
        }

        let domain = email
            .rsplit_once('@')
            .map(|(_, domain)| domain.to_owned())
            .unwrap_or_default();

        let mail = match self.domains.get(&domain) {
            Some(mail) => *mail,
            None => {
                let mail = self.lookup(&domain).await;
                self.domains.insert(domain, mail);
                mail
            }
        };

        evaluate(&email, Some(mail))
    }

    async fn lookup(&self, domain: &str) -> DomainMail {
        let Some(resolver) = &self.resolver else {
            return DomainMail::Unknown;
        };
        let name = format!("{domain}.");

        match resolver.lookup(name.as_str(), RecordType::MX).await {
            Ok(lookup) => {
                let exchanges: Vec<String> = lookup
                    .answers()
                    .iter()
                    .filter_map(|record| match &record.data {
                        RData::MX(mx) => Some(mx.exchange.to_utf8()),
                        _ => None,
                    })
                    .collect();

                if exchanges.is_empty() {
                    self.address_fallback(&name).await
                } else if exchanges.iter().all(|exchange| exchange == "." || exchange.is_empty()) {
                    DomainMail::NullMx
                } else {
                    DomainMail::Mx
                }
            }
            Err(error) if error.is_nx_domain() => DomainMail::Missing,
            Err(error) if error.is_no_records_found() => self.address_fallback(&name).await,
            Err(_) => DomainMail::Unknown,
        }
    }

    async fn address_fallback(&self, name: &str) -> DomainMail {
        let Some(resolver) = &self.resolver else {
            return DomainMail::Unknown;
        };

        match resolver.lookup(name, RecordType::A).await {
            Ok(lookup) if !lookup.answers().is_empty() => DomainMail::AddressOnly,
            Ok(_) => DomainMail::Missing,
            Err(error) if error.is_nx_domain() || error.is_no_records_found() => DomainMail::Missing,
            Err(_) => DomainMail::Unknown,
        }
    }
}

impl Default for Verifier {
    fn default() -> Self {
        Self::new()
    }
}

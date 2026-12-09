use hickory_resolver::TokioResolver;
use hickory_resolver::config::{CLOUDFLARE, GOOGLE, ResolverConfig};
use hickory_resolver::net::runtime::TokioRuntimeProvider;
use hickory_resolver::proto::rr::{RData, RecordType};
use serde::Serialize;

/// The raw DNS answers a domain check needs. Lookups fill it; `evaluate` judges it,
/// so the judging can be tested with fixtures and no network.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub root_txt: Vec<String>,
    pub dkim_txt: Vec<String>,
    pub dmarc_txt: Vec<String>,
    pub mx: Vec<MxHost>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MxHost {
    pub preference: u16,
    pub exchange: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Pass,
    Warn,
    Fail,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Pass => "pass",
            Status::Warn => "warn",
            Status::Fail => "fail",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Check {
    pub status: Status,
    pub record: Option<String>,
    pub advice: Option<String>,
}

impl Check {
    fn pass(record: String) -> Self {
        Self {
            status: Status::Pass,
            record: Some(record),
            advice: None,
        }
    }

    fn warn(record: Option<String>, advice: String) -> Self {
        Self {
            status: Status::Warn,
            record,
            advice: Some(advice),
        }
    }

    fn fail(record: Option<String>, advice: String) -> Self {
        Self {
            status: Status::Fail,
            record,
            advice: Some(advice),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub spf: Check,
    pub dkim: Check,
    pub dmarc: Check,
    pub mx: Check,
    pub mx_hosts: Vec<MxHost>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Recommendation {
    pub record: &'static str,
    pub status: Status,
    pub message: String,
}

impl Report {
    /// A domain is ready to send from when nothing fails and replies can arrive.
    pub fn verified(&self) -> bool {
        [&self.spf, &self.dkim, &self.dmarc, &self.mx]
            .iter()
            .all(|check| check.status != Status::Fail)
    }

    pub fn recommendations(&self) -> Vec<Recommendation> {
        [
            ("SPF", &self.spf),
            ("DKIM", &self.dkim),
            ("DMARC", &self.dmarc),
            ("MX", &self.mx),
        ]
        .into_iter()
        .filter_map(|(record, check)| {
            check.advice.clone().map(|message| Recommendation {
                record,
                status: check.status,
                message,
            })
        })
        .collect()
    }
}

/// SPF mechanisms that each cost a DNS lookup; receivers stop at ten (RFC 7208 §4.6.4).
const SPF_LOOKUP_MECHANISMS: [&str; 6] = ["include:", "a", "mx", "ptr", "exists:", "redirect="];

pub fn evaluate(domain: &str, selector: &str, snapshot: &Snapshot) -> Report {
    Report {
        spf: check_spf(domain, &snapshot.root_txt),
        dkim: check_dkim(domain, selector, &snapshot.dkim_txt),
        dmarc: check_dmarc(domain, &snapshot.dmarc_txt),
        mx: check_mx(domain, &snapshot.mx),
        mx_hosts: snapshot.mx.clone(),
    }
}

fn starts_with_tag(record: &str, tag: &str) -> bool {
    record
        .trim_start()
        .get(..tag.len())
        .is_some_and(|start| start.eq_ignore_ascii_case(tag))
}

pub fn check_spf(domain: &str, txt: &[String]) -> Check {
    let records: Vec<&String> = txt.iter().filter(|record| starts_with_tag(record, "v=spf1")).collect();

    let record = match records.as_slice() {
        [] => {
            return Check::fail(
                None,
                format!(
                    "Add a TXT record at {domain} with \"v=spf1 include:_spf.google.com ~all\" \
                     (swap the include for your provider: spf.protection.outlook.com for Microsoft 365, \
                     zoho.eu or zoho.com for Zoho)."
                ),
            );
        }
        [record] => (*record).clone(),
        _ => {
            return Check::fail(
                Some(
                    records
                        .iter()
                        .map(|record| record.as_str())
                        .collect::<Vec<_>>()
                        .join(" | "),
                ),
                format!(
                    "{domain} has {} SPF records. Merge them into one TXT record; receivers treat several as an error.",
                    records.len()
                ),
            );
        }
    };

    let terms: Vec<String> = record.split_whitespace().skip(1).map(str::to_ascii_lowercase).collect();

    let lookups = terms
        .iter()
        .map(|term| term.trim_start_matches(['+', '-', '~', '?']))
        .filter(|term| {
            SPF_LOOKUP_MECHANISMS.iter().any(|mechanism| {
                if mechanism.ends_with([':', '=']) {
                    term.starts_with(mechanism)
                } else {
                    *term == *mechanism
                        || term.starts_with(&format!("{mechanism}:"))
                        || term.starts_with(&format!("{mechanism}/"))
                }
            })
        })
        .count();

    let all = terms.iter().find(|term| term.ends_with("all") && term.len() <= 4);

    match all.map(String::as_str) {
        Some("+all") | Some("all") => Check::fail(
            Some(record),
            "SPF ends in \"+all\", which lets anyone send as this domain. Change it to \"~all\" or \"-all\"."
                .to_owned(),
        ),
        _ if lookups > 10 => Check::warn(
            Some(record),
            format!("SPF needs {lookups} DNS lookups; receivers stop at 10. Remove includes you no longer use."),
        ),
        Some("~all") | Some("-all") => Check::pass(record),
        Some(_) => Check::warn(
            Some(record),
            "SPF ends in \"?all\", which gives receivers no guidance. Use \"~all\" (or \"-all\" once you're sure)."
                .to_owned(),
        ),
        None if terms.iter().any(|term| term.starts_with("redirect=")) => Check::pass(record),
        None => Check::warn(
            Some(record),
            "SPF has no \"all\" mechanism. End it with \"~all\".".to_owned(),
        ),
    }
}

pub fn check_dkim(domain: &str, selector: &str, txt: &[String]) -> Check {
    let host = format!("{selector}._domainkey.{domain}");
    let joined = txt.join("");

    if joined.trim().is_empty() {
        return Check::fail(
            None,
            format!(
                "No DKIM key at {host}. Generate one in your provider's admin console \
                 (Google: Apps > Gmail > Authenticate email) and publish it as a TXT record, \
                 or change the selector if your provider uses a different one."
            ),
        );
    }

    let public_key = tag_value(&joined, "p");

    match public_key {
        Some(key) if !key.is_empty() => Check::pass(joined),
        Some(_) => Check::fail(
            Some(joined),
            format!("The DKIM key at {host} is empty (revoked). Publish a new key."),
        ),
        None => Check::fail(
            Some(joined),
            format!("The record at {host} has no \"p=\" public key. Re-copy it from your provider."),
        ),
    }
}

pub fn check_dmarc(domain: &str, txt: &[String]) -> Check {
    let records: Vec<&String> = txt
        .iter()
        .filter(|record| starts_with_tag(record, "v=DMARC1"))
        .collect();
    let suggestion = format!("v=DMARC1; p=none; rua=mailto:dmarc@{domain}");

    let record = match records.as_slice() {
        [] => {
            return Check::fail(
                None,
                format!("Add a TXT record at _dmarc.{domain} with \"{suggestion}\"."),
            );
        }
        [record] => (*record).clone(),
        _ => {
            return Check::fail(
                Some(
                    records
                        .iter()
                        .map(|record| record.as_str())
                        .collect::<Vec<_>>()
                        .join(" | "),
                ),
                format!("_dmarc.{domain} has {} DMARC records. Keep exactly one.", records.len()),
            );
        }
    };

    match tag_value(&record, "p").map(|policy| policy.to_ascii_lowercase()).as_deref() {
        Some("quarantine") | Some("reject") => Check::pass(record),
        Some("none") => Check::warn(
            Some(record),
            "DMARC policy is \"p=none\" (monitoring only). Once reports show only your own mail passing, move to \"p=quarantine\".".to_owned(),
        ),
        _ => Check::fail(Some(record), format!("The DMARC record has no valid \"p=\" policy. Use \"{suggestion}\".")),
    }
}

pub fn check_mx(domain: &str, hosts: &[MxHost]) -> Check {
    if hosts.is_empty() {
        return Check::fail(
            None,
            format!(
                "{domain} has no MX records, so replies to your campaigns will bounce. Add your provider's MX records."
            ),
        );
    }

    let mut sorted = hosts.to_vec();
    sorted.sort_by_key(|host| host.preference);

    Check::pass(
        sorted
            .iter()
            .map(|host| format!("{} {}", host.preference, host.exchange))
            .collect::<Vec<_>>()
            .join(", "),
    )
}

/// Reads `tag=value` from a `;`-separated record like DKIM or DMARC.
fn tag_value<'a>(record: &'a str, tag: &str) -> Option<&'a str> {
    record.split(';').find_map(|part| {
        let (name, value) = part.split_once('=')?;
        name.trim().eq_ignore_ascii_case(tag).then(|| value.trim())
    })
}

/// Google's and Cloudflare's resolvers, as receiving mail servers see the world: an ISP's
/// resolver can keep serving records for hours after they change.
pub fn public_resolver() -> laravel::Result<TokioResolver> {
    let mut servers = ResolverConfig::udp_and_tcp(&GOOGLE).into_parts().2;
    servers.extend(ResolverConfig::udp_and_tcp(&CLOUDFLARE).into_parts().2);

    TokioResolver::builder_with_config(
        ResolverConfig::from_name_servers(servers),
        TokioRuntimeProvider::default(),
    )
    .build()
    .map_err(|error| laravel::Error::msg(format!("DNS resolver unavailable: {error}")))
}

pub async fn lookup(domain: &str, selector: &str) -> laravel::Result<Snapshot> {
    let resolver = public_resolver()?;

    let fqdn = |name: String| format!("{}.", name.trim_end_matches('.'));

    let (root_txt, dkim_txt, dmarc_txt, mx) = tokio::join!(
        txt(&resolver, fqdn(domain.to_owned())),
        txt(&resolver, fqdn(format!("{selector}._domainkey.{domain}"))),
        txt(&resolver, fqdn(format!("_dmarc.{domain}"))),
        mx(&resolver, fqdn(domain.to_owned())),
    );

    Ok(Snapshot {
        root_txt: root_txt?,
        dkim_txt: dkim_txt?,
        dmarc_txt: dmarc_txt?,
        mx: mx?,
    })
}

async fn txt(resolver: &TokioResolver, name: String) -> laravel::Result<Vec<String>> {
    let lookup = match resolver.lookup(name.as_str(), RecordType::TXT).await {
        Ok(lookup) => lookup,
        Err(error) if error.is_no_records_found() || error.is_nx_domain() => return Ok(Vec::new()),
        Err(error) => return Err(laravel::Error::msg(format!("DNS lookup for {name} failed: {error}"))),
    };

    Ok(lookup
        .answers()
        .iter()
        .filter_map(|record| match &record.data {
            RData::TXT(txt) => Some(
                txt.txt_data
                    .iter()
                    .map(|part| String::from_utf8_lossy(part))
                    .collect::<String>(),
            ),
            _ => None,
        })
        .collect())
}

async fn mx(resolver: &TokioResolver, name: String) -> laravel::Result<Vec<MxHost>> {
    let lookup = match resolver.lookup(name.as_str(), RecordType::MX).await {
        Ok(lookup) => lookup,
        Err(error) if error.is_no_records_found() || error.is_nx_domain() => return Ok(Vec::new()),
        Err(error) => return Err(laravel::Error::msg(format!("DNS lookup for {name} failed: {error}"))),
    };

    Ok(lookup
        .answers()
        .iter()
        .filter_map(|record| match &record.data {
            RData::MX(mx) => Some(MxHost {
                preference: mx.preference,
                exchange: mx.exchange.to_utf8().trim_end_matches('.').to_owned(),
            }),
            _ => None,
        })
        .collect())
}

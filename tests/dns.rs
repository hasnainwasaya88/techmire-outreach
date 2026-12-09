use app::support::dns::{self, MxHost, Snapshot, Status};

fn txt(records: &[&str]) -> Vec<String> {
    records.iter().map(|record| (*record).to_owned()).collect()
}

fn google_mx() -> Vec<MxHost> {
    vec![
        MxHost {
            preference: 5,
            exchange: "alt1.aspmx.l.google.com".into(),
        },
        MxHost {
            preference: 1,
            exchange: "aspmx.l.google.com".into(),
        },
    ]
}

fn healthy() -> Snapshot {
    Snapshot {
        root_txt: txt(&["google-site-verification=abc", "v=spf1 include:_spf.google.com ~all"]),
        dkim_txt: txt(&["v=DKIM1; k=rsa; p=MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEA"]),
        dmarc_txt: txt(&["v=DMARC1; p=quarantine; rua=mailto:dmarc@techmire.example"]),
        mx: google_mx(),
    }
}

#[test]
fn a_fully_configured_domain_passes_every_check() {
    let report = dns::evaluate("techmire.example", "google", &healthy());

    assert_eq!(report.spf.status, Status::Pass);
    assert_eq!(report.dkim.status, Status::Pass);
    assert_eq!(report.dmarc.status, Status::Pass);
    assert_eq!(report.mx.status, Status::Pass);
    assert!(report.verified());
    assert!(report.recommendations().is_empty());
    assert_eq!(
        report.spf.record.as_deref(),
        Some("v=spf1 include:_spf.google.com ~all")
    );
    assert_eq!(
        report.mx.record.as_deref(),
        Some("1 aspmx.l.google.com, 5 alt1.aspmx.l.google.com")
    );
}

#[test]
fn a_domain_with_no_records_fails_with_a_fix_for_each() {
    let report = dns::evaluate("school.example", "google", &Snapshot::default());

    assert_eq!(report.spf.status, Status::Fail);
    assert_eq!(report.dkim.status, Status::Fail);
    assert_eq!(report.dmarc.status, Status::Fail);
    assert_eq!(report.mx.status, Status::Fail);
    assert!(!report.verified());

    let recommendations = report.recommendations();
    assert_eq!(recommendations.len(), 4);
    assert!(
        recommendations[0]
            .message
            .contains("v=spf1 include:_spf.google.com ~all")
    );
    assert!(recommendations[1].message.contains("google._domainkey.school.example"));
    assert!(recommendations[2].message.contains("_dmarc.school.example"));
    assert!(recommendations[2].message.contains("rua=mailto:dmarc@school.example"));
}

#[test]
fn spf_checks_the_all_mechanism() {
    let spf = |record: &str| dns::check_spf("d.example", &txt(&[record]));

    assert_eq!(spf("v=spf1 include:_spf.google.com -all").status, Status::Pass);
    assert_eq!(spf("v=spf1 include:_spf.google.com ~all").status, Status::Pass);
    assert_eq!(spf("V=SPF1 include:_spf.google.com ~ALL").status, Status::Pass);
    assert_eq!(spf("v=spf1 include:_spf.google.com ?all").status, Status::Warn);
    assert_eq!(spf("v=spf1 include:_spf.google.com").status, Status::Warn);
    assert_eq!(spf("v=spf1 include:_spf.google.com +all").status, Status::Fail);
    assert_eq!(spf("v=spf1 redirect=_spf.example.net").status, Status::Pass);
}

#[test]
fn more_than_one_spf_record_fails() {
    let check = dns::check_spf(
        "d.example",
        &txt(&["v=spf1 include:_spf.google.com ~all", "v=spf1 mx -all"]),
    );

    assert_eq!(check.status, Status::Fail);
    assert!(check.advice.unwrap().contains("Merge"));
}

#[test]
fn spf_over_ten_dns_lookups_warns() {
    let includes = (1..=11)
        .map(|n| format!("include:spf{n}.example.net"))
        .collect::<Vec<_>>()
        .join(" ");
    let check = dns::check_spf("d.example", &[format!("v=spf1 {includes} ~all")]);

    assert_eq!(check.status, Status::Warn);
    assert!(check.advice.unwrap().contains("11 DNS lookups"));
}

#[test]
fn dkim_records_split_across_strings_are_joined_and_revoked_keys_fail() {
    let split = dns::check_dkim(
        "d.example",
        "google",
        &txt(&["v=DKIM1; k=rsa; p=MIIBIjAN", "BgkqhkiG9w0BAQEF"]),
    );
    assert_eq!(split.status, Status::Pass);
    assert_eq!(
        split.record.as_deref(),
        Some("v=DKIM1; k=rsa; p=MIIBIjANBgkqhkiG9w0BAQEF")
    );

    let revoked = dns::check_dkim("d.example", "google", &txt(&["v=DKIM1; p="]));
    assert_eq!(revoked.status, Status::Fail);
    assert!(revoked.advice.unwrap().contains("revoked"));

    let custom_selector = dns::check_dkim("d.example", "selector1", &[]);
    assert!(
        custom_selector
            .advice
            .unwrap()
            .contains("selector1._domainkey.d.example")
    );
}

#[test]
fn dmarc_policy_strength_sets_the_status() {
    let dmarc = |record: &str| dns::check_dmarc("d.example", &txt(&[record]));

    assert_eq!(dmarc("v=DMARC1; p=reject").status, Status::Pass);
    assert_eq!(dmarc("v=DMARC1;p=quarantine;pct=100").status, Status::Pass);
    assert_eq!(dmarc("v=DMARC1; p=none; rua=mailto:x@d.example").status, Status::Warn);
    assert_eq!(dmarc("v=DMARC1; rua=mailto:x@d.example").status, Status::Fail);
    assert_eq!(
        dns::check_dmarc("d.example", &txt(&["v=DMARC1; p=none", "v=DMARC1; p=reject"])).status,
        Status::Fail
    );
}

#[test]
fn warnings_still_count_as_verified() {
    let mut snapshot = healthy();
    snapshot.dmarc_txt = txt(&["v=DMARC1; p=none"]);

    let report = dns::evaluate("techmire.example", "google", &snapshot);

    assert_eq!(report.dmarc.status, Status::Warn);
    assert!(report.verified());
    assert_eq!(report.recommendations().len(), 1);
    assert_eq!(report.recommendations()[0].record, "DMARC");
}

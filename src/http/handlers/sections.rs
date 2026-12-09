use laravel::inertia::{self, Page, props};

fn coming_soon(section: &str, summary: &str) -> Page {
    inertia::render("ComingSoon", props! { "section" => section, "summary" => summary })
}

pub async fn mailboxes() -> Page {
    coming_soon("Mailboxes", "Connect SMTP/IMAP mailboxes and set daily sending limits.")
}

pub async fn domains() -> Page {
    coming_soon("Domains", "Track SPF, DKIM and DMARC for each sending domain.")
}

pub async fn campaigns() -> Page {
    coming_soon("Campaigns", "Build multi-step sequences and schedule sending.")
}

pub async fn inbox() -> Page {
    coming_soon("Inbox", "Read and reply to every mailbox's replies in one place.")
}

pub async fn suppression() -> Page {
    coming_soon("Suppression", "Unsubscribes, bounces and do-not-contact domains.")
}

pub async fn settings() -> Page {
    coming_soon("Settings", "Organization, members, roles and permissions.")
}

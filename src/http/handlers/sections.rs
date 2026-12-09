use laravel::inertia::{self, Page, props};

fn coming_soon(section: &str, summary: &str) -> Page {
    inertia::render("ComingSoon", props! { "section" => section, "summary" => summary })
}

pub async fn campaigns() -> Page {
    coming_soon("Campaigns", "Build multi-step sequences and schedule sending.")
}

pub async fn inbox() -> Page {
    coming_soon("Inbox", "Read and reply to every mailbox's replies in one place.")
}

use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Sentry {
    #[env("SENTRY_DSN")]
    pub dsn: Option<String>,
}

/// Whether anyone may create an account and organization from /register. Off on a public
/// deployment: people join by invitation instead.
#[derive(Debug, Clone, Section)]
pub struct Signup {
    #[env("REGISTRATION_OPEN", default = true)]
    pub open: bool,
}

/// Addresses the app was served at before, comma-separated, e.g. an old tunnel address. Unsubscribe
/// links already sent were signed for those addresses, so they keep working after a move.
#[derive(Debug, Clone, Section)]
pub struct LegacyUrls {
    #[env("LEGACY_APP_URLS")]
    pub urls: Option<String>,
}

impl LegacyUrls {
    /// Each address as an origin: scheme and host, no trailing slash.
    pub fn origins(&self) -> Vec<String> {
        self.urls
            .as_deref()
            .unwrap_or_default()
            .split(',')
            .map(|url| url.trim().trim_end_matches('/').to_owned())
            .filter(|url| !url.is_empty())
            .collect()
    }
}

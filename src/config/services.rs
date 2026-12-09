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

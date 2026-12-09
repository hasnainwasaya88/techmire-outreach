pub mod inbox;

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use async_imap::Client as ImapClient;
use lettre::message::Mailbox as Address;
use lettre::message::header::{ContentType, HeaderName, HeaderValue};
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpStream;
use tokio::time::timeout;

use crate::models::{Mailbox, Security};

const TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorKind {
    /// The provider rejected the username or password.
    Auth,
    /// Couldn't reach the server, or it hung up.
    Connection,
    Tls,
    /// The server refused the message or command for another reason.
    Rejected,
    /// The mailbox's settings are incomplete or invalid.
    Config,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderError {
    pub kind: ErrorKind,
    pub message: String,
    /// The SMTP reply code, when the server gave one.
    pub code: Option<u16>,
}

impl ProviderError {
    pub fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
            code: None,
        }
    }

    pub fn with_code(mut self, code: u16) -> Self {
        self.code = Some(code);
        self
    }

    /// A 4xx reply or a dropped connection: worth trying again later.
    pub fn is_temporary(&self) -> bool {
        match self.code {
            Some(code) => (400..500).contains(&code),
            None => matches!(self.kind, ErrorKind::Connection | ErrorKind::Tls),
        }
    }

    pub fn is_auth(&self) -> bool {
        self.kind == ErrorKind::Auth
    }
}

impl fmt::Display for ProviderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

#[derive(Clone, Debug, Default)]
pub struct OutgoingEmail {
    pub to: String,
    pub subject: String,
    pub text: String,
    /// Without angle brackets, e.g. `abc123@techmiresolutions.co.uk`.
    pub message_id: Option<String>,
    pub in_reply_to: Option<String>,
    pub references: Option<String>,
    /// The one-click unsubscribe URL (RFC 8058), sent as `List-Unsubscribe`.
    pub unsubscribe_url: Option<String>,
}

/// A way of sending from, and reading, a mailbox. App-password SMTP/IMAP is the first;
/// OAuth (Gmail API, Microsoft Graph) providers implement the same trait later.
#[allow(async_fn_in_trait)]
pub trait MailProvider {
    async fn test_smtp(&self) -> Result<(), ProviderError>;
    async fn test_imap(&self) -> Result<(), ProviderError>;
    /// Returns the server's final reply, e.g. `250 2.0.0 OK ...`.
    async fn send(&self, email: &OutgoingEmail) -> Result<String, ProviderError>;
}

/// SMTP reply codes that mean the credentials were refused (RFC 4954 §6, plus Gmail's 534
/// "application-specific password required").
pub fn smtp_code_kind(code: u16) -> ErrorKind {
    match code {
        530 | 534 | 535 => ErrorKind::Auth,
        421 => ErrorKind::Connection,
        _ => ErrorKind::Rejected,
    }
}

#[derive(Clone)]
struct Endpoint {
    host: String,
    port: u16,
    security: Security,
    username: String,
    password: String,
}

pub struct SmtpImap {
    from: Address,
    reply_to: Option<Address>,
    signature: Option<String>,
    smtp: Endpoint,
    imap: Endpoint,
}

impl SmtpImap {
    pub fn for_mailbox(mailbox: &Mailbox) -> Result<Self, ProviderError> {
        let address = |email: &str, name: Option<&String>| -> Result<Address, ProviderError> {
            let email = email.parse().map_err(|_| {
                ProviderError::new(ErrorKind::Config, format!("\"{email}\" isn't a valid email address."))
            })?;
            Ok(Address::new(name.cloned(), email))
        };

        let endpoint = |protocol: &str,
                        host: &Option<String>,
                        port: Option<i32>,
                        security: Security,
                        username: &Option<String>,
                        password: Option<&String>| {
            let host = host
                .as_deref()
                .map(str::trim)
                .filter(|host| !host.is_empty())
                .ok_or_else(|| ProviderError::new(ErrorKind::Config, format!("Set the {protocol} host.")))?;
            let port = port
                .and_then(|port| u16::try_from(port).ok())
                .ok_or_else(|| ProviderError::new(ErrorKind::Config, format!("Set a valid {protocol} port.")))?;
            let password = password.cloned().ok_or_else(|| {
                ProviderError::new(
                    ErrorKind::Config,
                    format!("Enter the {protocol} password (app password)."),
                )
            })?;

            Ok::<_, ProviderError>(Endpoint {
                host: host.to_owned(),
                port,
                security,
                username: username.clone().unwrap_or_else(|| mailbox.email.clone()),
                password,
            })
        };

        Ok(Self {
            from: address(&mailbox.email, mailbox.from_name.as_ref())?,
            reply_to: mailbox
                .reply_to
                .as_deref()
                .filter(|email| !email.is_empty())
                .map(|email| address(email, None))
                .transpose()?,
            signature: mailbox
                .signature
                .clone()
                .filter(|signature| !signature.trim().is_empty()),
            smtp: endpoint(
                "SMTP",
                &mailbox.smtp_host,
                mailbox.smtp_port,
                mailbox.smtp_security,
                &mailbox.smtp_username,
                mailbox.smtp_password.as_deref(),
            )?,
            imap: endpoint(
                "IMAP",
                &mailbox.imap_host,
                mailbox.imap_port,
                mailbox.imap_security,
                &mailbox.imap_username,
                mailbox.imap_password.as_deref(),
            )?,
        })
    }

    fn transport(&self) -> Result<AsyncSmtpTransport<Tokio1Executor>, ProviderError> {
        let smtp = &self.smtp;
        let builder = match smtp.security {
            Security::Ssl => AsyncSmtpTransport::<Tokio1Executor>::relay(&smtp.host).map_err(smtp_error)?,
            Security::Starttls => {
                AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&smtp.host).map_err(smtp_error)?
            }
            Security::None => AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&smtp.host),
        };

        Ok(builder
            .port(smtp.port)
            .credentials(Credentials::new(smtp.username.clone(), smtp.password.clone()))
            .timeout(Some(TIMEOUT))
            .build())
    }

    fn message(&self, email: &OutgoingEmail) -> Result<Message, ProviderError> {
        let to: Address = email.to.parse().map_err(|_| {
            ProviderError::new(
                ErrorKind::Config,
                format!("\"{}\" isn't a valid email address.", email.to),
            )
        })?;

        let mut builder = Message::builder()
            .from(self.from.clone())
            .to(to)
            .subject(&email.subject);

        if let Some(reply_to) = &self.reply_to {
            builder = builder.reply_to(reply_to.clone());
        }
        if let Some(id) = &email.message_id {
            builder = builder.message_id(Some(format!("<{id}>")));
        }
        if let Some(id) = &email.in_reply_to {
            builder = builder.in_reply_to(format!("<{id}>"));
        }
        if let Some(references) = &email.references {
            builder = builder.references(
                references
                    .split_whitespace()
                    .map(|id| format!("<{}>", id.trim_matches(['<', '>'])))
                    .collect::<Vec<_>>()
                    .join(" "),
            );
        }
        if let Some(url) = &email.unsubscribe_url {
            builder = builder
                .raw_header(HeaderValue::new(
                    HeaderName::new_from_ascii_str("List-Unsubscribe"),
                    format!("<{url}>"),
                ))
                .raw_header(HeaderValue::new(
                    HeaderName::new_from_ascii_str("List-Unsubscribe-Post"),
                    "List-Unsubscribe=One-Click".to_owned(),
                ));
        }

        let body = match &self.signature {
            Some(signature) => format!("{}\n\n-- \n{}", email.text, signature),
            None => email.text.clone(),
        };

        builder
            .header(ContentType::TEXT_PLAIN)
            .body(body)
            .map_err(|error| ProviderError::new(ErrorKind::Config, error.to_string()))
    }
}

impl MailProvider for SmtpImap {
    async fn test_smtp(&self) -> Result<(), ProviderError> {
        match self.transport()?.test_connection().await {
            Ok(true) => Ok(()),
            Ok(false) => Err(ProviderError::new(
                ErrorKind::Connection,
                "The SMTP server didn't respond.",
            )),
            Err(error) => Err(smtp_error(error)),
        }
    }

    async fn test_imap(&self) -> Result<(), ProviderError> {
        let imap = &self.imap;
        let tcp = timeout(TIMEOUT, TcpStream::connect((imap.host.as_str(), imap.port)))
            .await
            .map_err(|_| {
                ProviderError::new(
                    ErrorKind::Connection,
                    format!("Timed out connecting to {}:{}.", imap.host, imap.port),
                )
            })?
            .map_err(|error| {
                ProviderError::new(
                    ErrorKind::Connection,
                    format!("Couldn't reach {}:{}: {error}", imap.host, imap.port),
                )
            })?;

        let check = async {
            match imap.security {
                Security::Ssl => {
                    let tls = tls_connect(&imap.host, tcp).await?;
                    login_and_select(ImapClient::new(tls), true, imap).await
                }
                Security::Starttls => {
                    let mut client = ImapClient::new(tcp);
                    read_greeting(&mut client).await?;
                    client
                        .run_command_and_check_ok("STARTTLS", None)
                        .await
                        .map_err(|error| imap_error(error, false))?;
                    let tls = tls_connect(&imap.host, client.into_inner()).await?;
                    login_and_select(ImapClient::new(tls), false, imap).await
                }
                Security::None => login_and_select(ImapClient::new(tcp), true, imap).await,
            }
        };

        timeout(TIMEOUT, check)
            .await
            .map_err(|_| ProviderError::new(ErrorKind::Connection, "The IMAP server stopped responding."))?
    }

    async fn send(&self, email: &OutgoingEmail) -> Result<String, ProviderError> {
        let message = self.message(email)?;
        let response = self.transport()?.send(message).await.map_err(smtp_error)?;

        Ok(format!(
            "{} {}",
            response.code(),
            response.message().collect::<Vec<_>>().join(" ")
        ))
    }
}

fn smtp_error(error: lettre::transport::smtp::Error) -> ProviderError {
    let kind = if let Some(code) = error.status() {
        smtp_code_kind(u16::from(code))
    } else if error.is_tls() {
        ErrorKind::Tls
    } else if error.is_client() {
        ErrorKind::Config
    } else {
        ErrorKind::Connection
    };

    let provider_error = ProviderError::new(kind, format!("SMTP: {error}"));
    match error.status() {
        Some(code) => provider_error.with_code(u16::from(code)),
        None => provider_error,
    }
}

fn imap_error(error: async_imap::error::Error, during_login: bool) -> ProviderError {
    use async_imap::error::Error;

    let kind = match &error {
        Error::No(_) | Error::Bad(_) if during_login => ErrorKind::Auth,
        Error::No(_) | Error::Bad(_) => ErrorKind::Rejected,
        Error::Io(_) | Error::ConnectionLost => ErrorKind::Connection,
        _ => ErrorKind::Rejected,
    };

    ProviderError::new(kind, format!("IMAP: {error}"))
}

#[allow(deprecated)] // rustls 0.23.48 nudges toward aws-lc-rs; this app links only ring.
async fn tls_connect(host: &str, tcp: TcpStream) -> Result<tokio_rustls::client::TlsStream<TcpStream>, ProviderError> {
    let mut roots = rustls::RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());

    let config = rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .with_safe_default_protocol_versions()
        .map_err(|error| ProviderError::new(ErrorKind::Tls, error.to_string()))?
        .with_root_certificates(roots)
        .with_no_client_auth();

    let name = rustls::pki_types::ServerName::try_from(host.to_owned())
        .map_err(|_| ProviderError::new(ErrorKind::Config, format!("\"{host}\" isn't a valid host name.")))?;

    tokio_rustls::TlsConnector::from(Arc::new(config))
        .connect(name, tcp)
        .await
        .map_err(|error| ProviderError::new(ErrorKind::Tls, format!("TLS with {host} failed: {error}")))
}

async fn read_greeting<T>(client: &mut ImapClient<T>) -> Result<(), ProviderError>
where
    T: AsyncRead + AsyncWrite + Unpin + fmt::Debug + Send,
{
    match client.read_response().await {
        Ok(Some(_)) => Ok(()),
        Ok(None) => Err(ProviderError::new(
            ErrorKind::Connection,
            "The IMAP server closed the connection.",
        )),
        Err(error) => Err(ProviderError::new(ErrorKind::Connection, format!("IMAP: {error}"))),
    }
}

async fn login_and_select<T>(mut client: ImapClient<T>, greeting: bool, imap: &Endpoint) -> Result<(), ProviderError>
where
    T: AsyncRead + AsyncWrite + Unpin + fmt::Debug + Send,
{
    if greeting {
        read_greeting(&mut client).await?;
    }

    let mut session = client
        .login(&imap.username, &imap.password)
        .await
        .map_err(|(error, _)| imap_error(error, true))?;

    session
        .select("INBOX")
        .await
        .map_err(|error| imap_error(error, false))?;
    let _ = session.logout().await;

    Ok(())
}

/// Sends through the mailbox's provider, or through the fake outbox when a test installed one.
pub async fn send_from(mailbox: &Mailbox, email: &OutgoingEmail) -> Result<String, ProviderError> {
    if let Some(result) = fake::take(&mailbox.email, email) {
        return result;
    }

    SmtpImap::for_mailbox(mailbox)?.send(email).await
}

/// A stand-in SMTP server for tests, keyed by the sending address so parallel tests don't mix.
pub mod fake {
    use std::collections::{HashMap, VecDeque};
    use std::sync::{LazyLock, Mutex};

    use super::{OutgoingEmail, ProviderError};

    #[derive(Default)]
    struct Outbox {
        sent: Vec<OutgoingEmail>,
        replies: VecDeque<Result<String, ProviderError>>,
    }

    static OUTBOXES: LazyLock<Mutex<HashMap<String, Outbox>>> = LazyLock::new(Default::default);

    fn outboxes() -> std::sync::MutexGuard<'static, HashMap<String, Outbox>> {
        OUTBOXES.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Accept everything this address sends from now on, recording it.
    pub fn install(sender: &str) {
        outboxes().insert(sender.to_lowercase(), Outbox::default());
    }

    /// Queue the reply for this address's next send (otherwise it's accepted).
    pub fn reply_with(sender: &str, reply: Result<String, ProviderError>) {
        outboxes()
            .entry(sender.to_lowercase())
            .or_default()
            .replies
            .push_back(reply);
    }

    pub fn sent(sender: &str) -> Vec<OutgoingEmail> {
        outboxes()
            .get(&sender.to_lowercase())
            .map(|outbox| outbox.sent.clone())
            .unwrap_or_default()
    }

    pub(super) fn take(sender: &str, email: &OutgoingEmail) -> Option<Result<String, ProviderError>> {
        let mut outboxes = outboxes();
        let outbox = outboxes.get_mut(&sender.to_lowercase())?;
        let reply = outbox
            .replies
            .pop_front()
            .unwrap_or_else(|| Ok("250 2.0.0 OK (fake)".to_owned()));
        if reply.is_ok() {
            outbox.sent.push(email.clone());
        }
        Some(reply)
    }
}

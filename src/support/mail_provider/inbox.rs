//! Reading new mail from a mailbox's INBOX over IMAP, read-only (EXAMINE and BODY.PEEK),
//! so the inbox never marks anything read in the person's own mail client.

use std::fmt;
use std::time::Duration;

use async_imap::Client as ImapClient;
use futures_util::StreamExt;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpStream;
use tokio::time::timeout;

use super::{Endpoint, ErrorKind, ProviderError, SmtpImap, imap_error, read_greeting, tls_connect};
use crate::models::{Mailbox, Security};

const FETCH_TIMEOUT: Duration = Duration::from_secs(90);

/// Where the last sync stopped.
#[derive(Clone, Debug, Default)]
pub struct Cursor {
    pub uid_validity: Option<u32>,
    pub last_uid: Option<u32>,
    /// For a first sync (or after the server renumbered the mailbox): an IMAP date such
    /// as `25-Nov-2026`, the oldest mail to look at.
    pub since: String,
}

pub struct FetchedMessage {
    pub uid: u32,
    pub raw: Vec<u8>,
}

pub struct Fetched {
    pub uid_validity: u32,
    /// Oldest first.
    pub messages: Vec<FetchedMessage>,
    /// The UID to continue after next time.
    pub last_uid: Option<u32>,
}

impl SmtpImap {
    pub async fn fetch_inbox(&self, cursor: &Cursor, limit: usize) -> Result<Fetched, ProviderError> {
        let imap = &self.imap;
        let tcp = timeout(super::TIMEOUT, TcpStream::connect((imap.host.as_str(), imap.port)))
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

        let fetch = async {
            match imap.security {
                Security::Ssl => {
                    let tls = tls_connect(&imap.host, tcp).await?;
                    fetch_new(ImapClient::new(tls), true, imap, cursor, limit).await
                }
                Security::Starttls => {
                    let mut client = ImapClient::new(tcp);
                    read_greeting(&mut client).await?;
                    client
                        .run_command_and_check_ok("STARTTLS", None)
                        .await
                        .map_err(|error| imap_error(error, false))?;
                    let tls = tls_connect(&imap.host, client.into_inner()).await?;
                    fetch_new(ImapClient::new(tls), false, imap, cursor, limit).await
                }
                Security::None => fetch_new(ImapClient::new(tcp), true, imap, cursor, limit).await,
            }
        };

        timeout(FETCH_TIMEOUT, fetch)
            .await
            .map_err(|_| ProviderError::new(ErrorKind::Connection, "The IMAP server stopped responding."))?
    }
}

async fn fetch_new<T>(
    mut client: ImapClient<T>,
    greeting: bool,
    imap: &Endpoint,
    cursor: &Cursor,
    limit: usize,
) -> Result<Fetched, ProviderError>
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

    let inbox = session
        .examine("INBOX")
        .await
        .map_err(|error| imap_error(error, false))?;
    let uid_validity = inbox.uid_validity.unwrap_or(0);
    let newest_on_server = inbox.uid_next.map(|next| next.saturating_sub(1));

    let continuing = match cursor.last_uid {
        Some(last) if cursor.uid_validity == Some(uid_validity) => Some(last),
        _ => None,
    };
    let query = match continuing {
        Some(last) => format!("UID {}:*", last + 1),
        None => format!("SINCE {}", cursor.since),
    };

    let mut uids: Vec<u32> = session
        .uid_search(&query)
        .await
        .map_err(|error| imap_error(error, false))?
        .into_iter()
        .filter(|uid| continuing.is_none_or(|last| *uid > last))
        .collect();
    uids.sort_unstable();
    let truncated = uids.len() > limit;
    uids.truncate(limit);

    let mut messages = Vec::with_capacity(uids.len());
    if !uids.is_empty() {
        let set = uids.iter().map(u32::to_string).collect::<Vec<_>>().join(",");
        let mut stream = session
            .uid_fetch(set, "(UID BODY.PEEK[])")
            .await
            .map_err(|error| imap_error(error, false))?;

        while let Some(item) = stream.next().await {
            let fetch = item.map_err(|error| imap_error(error, false))?;
            if let (Some(uid), Some(body)) = (fetch.uid, fetch.body()) {
                messages.push(FetchedMessage {
                    uid,
                    raw: body.to_vec(),
                });
            }
        }
    }
    messages.sort_by_key(|message| message.uid);
    let _ = session.logout().await;

    let last_uid = if truncated {
        uids.last().copied()
    } else {
        [uids.last().copied(), newest_on_server, continuing]
            .into_iter()
            .flatten()
            .max()
    };

    Ok(Fetched {
        uid_validity,
        messages,
        last_uid,
    })
}

/// Reads through the mailbox's provider, or from the fake inbox when a test filled one.
pub async fn fetch_from(mailbox: &Mailbox, cursor: &Cursor, limit: usize) -> Result<Fetched, ProviderError> {
    if let Some(fetched) = fake::take(&mailbox.email, cursor) {
        return fetched;
    }

    SmtpImap::for_mailbox(mailbox)?.fetch_inbox(cursor, limit).await
}

/// A stand-in IMAP server for tests, keyed by mailbox address so parallel tests don't mix.
pub mod fake {
    use std::collections::HashMap;
    use std::sync::{LazyLock, Mutex};

    use super::{Cursor, Fetched, FetchedMessage, ProviderError};

    #[derive(Default)]
    struct Inbox {
        messages: Vec<FetchedMessage>,
        error: Option<ProviderError>,
    }

    static INBOXES: LazyLock<Mutex<HashMap<String, Inbox>>> = LazyLock::new(Default::default);

    /// Puts an email in the fake INBOX, with the next UID.
    pub fn deliver(mailbox: &str, raw: &str) {
        let mut inboxes = INBOXES.lock().unwrap();
        let inbox = inboxes.entry(mailbox.to_owned()).or_default();
        let uid = inbox.messages.last().map_or(1, |message| message.uid + 1);
        inbox.messages.push(FetchedMessage {
            uid,
            raw: raw.as_bytes().to_vec(),
        });
    }

    /// Makes the next fetch from this mailbox fail.
    pub fn fail(mailbox: &str, error: ProviderError) {
        INBOXES.lock().unwrap().entry(mailbox.to_owned()).or_default().error = Some(error);
    }

    pub(super) fn take(mailbox: &str, cursor: &Cursor) -> Option<Result<Fetched, ProviderError>> {
        let mut inboxes = INBOXES.lock().unwrap();
        let inbox = inboxes.get_mut(mailbox)?;

        if let Some(error) = inbox.error.take() {
            return Some(Err(error));
        }

        let after = cursor.last_uid.unwrap_or(0);
        let messages = inbox
            .messages
            .iter()
            .filter(|message| message.uid > after)
            .map(|message| FetchedMessage {
                uid: message.uid,
                raw: message.raw.clone(),
            })
            .collect::<Vec<_>>();
        let last_uid = messages.last().map(|message| message.uid).or(cursor.last_uid);

        Some(Ok(Fetched {
            uid_validity: 1,
            messages,
            last_uid,
        }))
    }
}

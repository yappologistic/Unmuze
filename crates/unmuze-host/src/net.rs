//! HTTPS, and only HTTPS.
//!
//! A download has no time limit, because a slow line is not an error. Connecting has one, and so
//! has every wait for the next bytes.
//!
//! Each request reads on a thread of its own and hands the parts over. Whoever asked owns the file
//! and waits for the next part or for a cancel, whichever comes first. Closing the socket would
//! not do: on Windows that does not wake a read, and nothing wakes a connection being made.

#[cfg(test)]
mod tests;

use std::fs::{self, File};
use std::io::{self, ErrorKind, Read, Write};
use std::net::{IpAddr, Ipv4Addr};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use ring::digest::{Context, SHA256};
use ureq::config::Config;
use ureq::http::{StatusCode, Uri, header};
use ureq::tls::{RootCerts, TlsConfig};
use ureq::unversioned::resolver::DefaultResolver;
use ureq::unversioned::transport::{ConnectionDetails, Connector, DefaultConnector};
use ureq::{Agent, Proxy, Timeout};

const CONNECT: Duration = Duration::from_secs(15);
/// The longest wait for a server that says nothing.
const STALL: Duration = Duration::from_secs(30);
/// For a small answer as a whole, so a server that drips cannot hold a worker.
const SMALL: Duration = Duration::from_secs(60);
const MAX_REDIRECTS: u32 = 10;
const PROGRESS_EVERY: Duration = Duration::from_millis(100);
const CHUNK: usize = 64 * 1024;
/// Parts that wait for the disk.
const AHEAD: usize = 4;

/// Errors are sentences, ready to be shown.
pub type Result<T> = std::result::Result<T, String>;

/// An answer, whatever its status.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Text {
    pub status: u16,
    pub body: String,
}

/// A file that is complete on the disk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Saved {
    pub bytes: u64,
    /// Lower-case hex of what was written.
    pub sha256: String,
}

/// Stops one fetch from another thread, also while it waits for the server.
#[derive(Clone, Debug, Default)]
pub struct Cancel(Arc<CancelState>);

#[derive(Debug, Default)]
struct CancelState {
    asked: AtomicBool,
    fetch: Mutex<Option<Fetch>>,
}

#[derive(Debug)]
struct Fetch {
    /// Its own, so that shutting it down ends the reading thread early where that works.
    agent: Agent,
    wake: SyncSender<Step>,
}

impl Cancel {
    pub fn cancel(&self) {
        self.0.asked.store(true, Ordering::SeqCst);
        let fetch = self
            .0
            .fetch
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(fetch) = fetch {
            // With no room left the other side is awake already.
            let _ = fetch.wake.try_send(Step::End(Err(stopped())));
            fetch.agent.shutdown();
        }
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.asked.load(Ordering::SeqCst)
    }

    /// False when it was cancelled before the fetch began.
    fn watch(&self, fetch: Fetch) -> bool {
        *self.0.fetch.lock().unwrap_or_else(PoisonError::into_inner) = Some(fetch);
        !self.is_cancelled()
    }
}

/// What the reading thread hands over: one head, parts, one end.
#[derive(Debug)]
enum Step {
    Head(Head),
    Part(Vec<u8>),
    End(Result<()>),
}

#[derive(Clone, Debug)]
struct Head {
    status: StatusCode,
    /// 0 when the server does not say.
    total: u64,
    location: Option<Vec<u8>>,
}

/// The rest of an answer whose head has come.
struct Parts<'a> {
    steps: Receiver<Step>,
    cancel: &'a Cancel,
}

impl Parts<'_> {
    fn step(&self) -> Result<Step> {
        // `Cancel` holds a sender as long as the fetch lasts, so this ends by a step.
        let step = self
            .steps
            .recv()
            .unwrap_or_else(|_| Step::End(Err(stopped())));
        if self.cancel.is_cancelled() {
            Err(stopped())
        } else {
            Ok(step)
        }
    }

    /// The next part, or nothing at the end.
    fn next(&self) -> Result<Option<Vec<u8>>> {
        match self.step()? {
            Step::Part(part) => Ok(Some(part)),
            Step::End(end) => end.map(|()| None),
            Step::Head(_) => Ok(Some(Vec::new())),
        }
    }
}

/// Makes requests. A clone shares the connections that wait to be used again.
#[derive(Clone, Debug)]
pub struct Client {
    files: Config,
    texts: Config,
    redirects: Config,
    connector: Shared,
    /// The one agent that lasts. Every other request has its own, so it can be shut down alone.
    pictures: Agent,
}

impl Default for Client {
    fn default() -> Self {
        Self::new()
    }
}

impl Client {
    /// With the certificates the system trusts and the proxy it names.
    pub fn new() -> Self {
        Self::build(
            RootCerts::PlatformVerifier,
            Proxy::try_from_env().as_ref(),
            CONNECT,
            STALL,
        )
    }

    fn build(roots: RootCerts, proxy: Option<&Proxy>, connect: Duration, stall: Duration) -> Self {
        let tls = TlsConfig::builder()
            .root_certs(roots)
            .unversioned_rustls_crypto_provider(Arc::new(crypto()))
            .build();
        let outside = Outside {
            proxy: proxy.map(|proxy| proxy.uri().clone()),
        };
        let config = || {
            Agent::config_builder()
                .tls_config(tls.clone())
                .proxy(proxy.cloned())
                .https_only(true)
                .http_status_as_error(false)
                .max_redirects(MAX_REDIRECTS)
                .user_agent("Unmuze")
                .timeout_resolve(Some(connect))
                .timeout_connect(Some(connect))
                .timeout_per_read(Some(stall))
                .timeout_per_write(Some(stall))
                .timeout_recv_response(Some(stall * 2))
        };
        let texts = config().timeout_global(Some(SMALL)).build();
        let connector = Shared(Arc::new(DefaultConnector::new()));
        let pictures = agent(&texts, outside.chain(connector.clone()));
        Self {
            files: config().build(),
            texts,
            redirects: config().max_redirects(0).build(),
            connector,
            pictures,
        }
    }

    /// A small text, with whatever status the server gave it.
    pub fn fetch_text(&self, url: &str, max_bytes: u64, cancel: &Cancel) -> Result<Text> {
        let agent = agent(&self.texts, self.connector.clone());
        let (status, body) = small(agent, url, max_bytes, cancel)?;
        let body = String::from_utf8(body)
            .map_err(|_| format!("{} sent something that is not text.", host(url)))?;
        Ok(Text {
            status: status.as_u16(),
            body,
        })
    }

    /// A small file from an address that a stranger chose, kept in memory. Only a successful
    /// answer counts, and only the public internet is asked: a playlist must not reach a router
    /// or another program on this computer.
    pub fn fetch_bytes(&self, url: &str, max_bytes: u64) -> Result<Vec<u8>> {
        let (status, body) = small(self.pictures.clone(), url, max_bytes, &Cancel::default())?;
        if status == StatusCode::OK {
            Ok(body)
        } else {
            Err(answered(url, status))
        }
    }

    /// Writes `dest` and syncs it. `progress` hears the bytes so far and the size, or 0 when the
    /// server does not say, at most ten times a second and once at the end. After a failure
    /// there is no `dest`, unless the server never got as far as sending one.
    pub fn fetch_file(
        &self,
        url: &str,
        dest: &Path,
        max_bytes: u64,
        cancel: &Cancel,
        progress: &mut dyn FnMut(u64, u64),
    ) -> Result<Saved> {
        let agent = agent(&self.files, self.connector.clone());
        let (head, parts) = ask(agent, url, cancel)?;
        if head.status != StatusCode::OK {
            return Err(answered(url, head.status));
        }
        if head.total > max_bytes {
            return Err(too_big(url, max_bytes));
        }
        let mut file = File::create(dest).map_err(|error| cannot_write(&error))?;
        let sizes = (head.total, max_bytes);
        let saved = copy(|| parts.next(), &mut file, url, sizes, progress).and_then(|saved| {
            file.sync_all()
                .map(|()| saved)
                .map_err(|error| cannot_write(&error))
        });
        drop(file);
        if saved.is_err() {
            let _ = fs::remove_file(dest);
        }
        saved
    }

    /// Where one request leads, without going there. The address is absolute, and not always
    /// HTTPS. `None` when the answer was no redirect.
    pub fn redirect(&self, url: &str, cancel: &Cancel) -> Result<Option<String>> {
        let agent = agent(&self.redirects, self.connector.clone());
        let (head, _) = ask(agent, url, cancel)?;
        let Some(to) = head.location.filter(|_| head.status.is_redirection()) else {
            return Ok(None);
        };
        let to = String::from_utf8(to)
            .map_err(|_| format!("{} redirects to an address that cannot be read.", host(url)))?;
        Ok(Some(resolve(url, &to)))
    }
}

fn agent(config: &Config, connector: impl Connector) -> Agent {
    Agent::with_parts(config.clone(), connector, DefaultResolver::default())
}

/// The connector of all agents. It keeps the certificates of the system, which take longer to
/// read than the rest of a short request, and what a server gave to come back sooner.
#[derive(Clone, Debug)]
struct Shared(Arc<DefaultConnector>);

impl Connector for Shared {
    type Out = <DefaultConnector as Connector>::Out;

    fn connect(
        &self,
        details: &ConnectionDetails<'_>,
        chained: Option<()>,
    ) -> std::result::Result<Option<Self::Out>, ureq::Error> {
        self.0.connect(details, chained)
    }
}

/// Lets a connection through when it leads to the public internet. Every redirect comes by here,
/// and the addresses are those that will be connected to, so a name cannot change its mind.
#[derive(Debug)]
struct Outside {
    /// It may well be on this computer.
    proxy: Option<Uri>,
}

impl Connector for Outside {
    type Out = ();

    fn connect(
        &self,
        details: &ConnectionDetails<'_>,
        chained: Option<()>,
    ) -> std::result::Result<Option<()>, ureq::Error> {
        // Behind a proxy there are no addresses, and only the name can be judged.
        let outside = self.proxy.as_ref() == Some(details.uri)
            || details.uri.host().is_some_and(is_public_name)
                && details.addrs.iter().all(|addr| is_public(addr.ip()));
        if outside {
            Ok(chained)
        } else {
            Err(ureq::Error::HostNotFound)
        }
    }
}

/// An address in the public internet, or a name that can stand for one. `2130706433` and
/// `0x7f.1` are other ways to write 127.0.0.1.
fn is_public_name(host: &str) -> bool {
    let host = host.trim_matches(['[', ']']);
    if let Ok(address) = host.parse() {
        return is_public(address);
    }
    let name = host.strip_suffix('.').unwrap_or(host);
    name.rsplit_once('.').is_some_and(|(_, last)| {
        last.starts_with(|c: char| c.is_ascii_alphabetic())
            && !last.eq_ignore_ascii_case("localhost")
    })
}

fn is_public(address: IpAddr) -> bool {
    let address = match address {
        IpAddr::V4(address) => address,
        IpAddr::V6(address) => match address.segments() {
            // The two ways to carry an IPv4 address: mapped, and NAT64 of phone networks.
            [0, 0, 0, 0, 0, 0xffff, high, low] | [0x64, 0xff9b, 0, 0, 0, 0, high, low] => {
                Ipv4Addr::from(u32::from(high) << 16 | u32::from(low))
            }
            [first, ..] => return first & 0xe000 == 0x2000,
        },
    };
    let [first, second, ..] = address.octets();
    // 198.18.0.0/15 passes: some proxy programs give every public name an address from there.
    !(first == 0
        || first >= 224
        || (first == 100 && second & 0xc0 == 64)
        || address.is_private()
        || address.is_loopback()
        || address.is_link_local())
}

/// Starts a request and waits for the head of its answer.
fn ask<'a>(agent: Agent, url: &str, cancel: &'a Cancel) -> Result<(Head, Parts<'a>)> {
    let address = checked(url)?.to_owned();
    let (tell, steps) = sync_channel(AHEAD);
    if !cancel.watch(Fetch {
        agent: agent.clone(),
        wake: tell.clone(),
    }) {
        return Err(stopped());
    }
    let parts = Parts { steps, cancel };
    let reading = thread::Builder::new()
        .name("fetch".to_owned())
        .spawn(move || {
            let end = read(&agent, &address, &tell);
            // Nobody listens any more after a cancel or an error on the other side.
            let _ = tell.send(Step::End(end.map_err(|error| explain(&address, &error))));
        });
    reading.map_err(|error| format!("The system has no room for another task: {error}."))?;
    match parts.step()? {
        Step::Head(head) => Ok((head, parts)),
        Step::End(Err(why)) => Err(why),
        Step::Part(_) | Step::End(Ok(())) => Err(broke_off(url)),
    }
}

/// On the reading thread. A part that nobody takes ends it.
fn read(agent: &Agent, url: &str, tell: &SyncSender<Step>) -> std::result::Result<(), ureq::Error> {
    let response = agent.get(url).call()?;
    let location = response.headers().get(header::LOCATION);
    let head = Head {
        status: response.status(),
        total: response.body().content_length().unwrap_or(0),
        location: location.map(|to| to.as_bytes().to_vec()),
    };
    if tell.send(Step::Head(head)).is_err() {
        return Ok(());
    }
    // Without a limit of its own: every reader here counts for itself.
    let mut body = response
        .into_body()
        .into_with_config()
        .limit(u64::MAX)
        .reader();
    loop {
        let mut part = vec![0; CHUNK];
        let got = match body.read(&mut part) {
            Ok(0) => return Ok(()),
            Ok(got) => got,
            Err(error) if error.kind() == ErrorKind::Interrupted => continue,
            Err(error) => return Err(error.into()),
        };
        part.truncate(got);
        if tell.send(Step::Part(part)).is_err() {
            return Ok(());
        }
    }
}

#[expect(
    deprecated,
    reason = "ring has no post-quantum key exchange, which protects secrets for decades; what \
              travels here is public, and the other provider is several times the size"
)]
fn crypto() -> rustls::crypto::CryptoProvider {
    rustls::crypto::ring::default_provider()
}

/// Only an address that is HTTPS as it stands. The agent refuses the rest too, also after a
/// redirect; this gives it better words.
fn checked(url: &str) -> Result<&str> {
    match url.get(..8) {
        Some(scheme) if scheme.eq_ignore_ascii_case("https://") => Ok(url),
        _ => Err("Only secure addresses (https) can be opened.".to_owned()),
    }
}

fn small(agent: Agent, url: &str, max: u64, cancel: &Cancel) -> Result<(StatusCode, Vec<u8>)> {
    let (head, parts) = ask(agent, url, cancel)?;
    let mut body = Vec::new();
    while let Some(part) = parts.next()? {
        body.extend_from_slice(&part);
        if body.len() as u64 > max {
            return Err(too_big(url, max));
        }
    }
    Ok((head.status, body))
}

fn copy(
    next: impl Fn() -> Result<Option<Vec<u8>>>,
    to: &mut impl Write,
    url: &str,
    (total, max): (u64, u64),
    progress: &mut dyn FnMut(u64, u64),
) -> Result<Saved> {
    let mut hash = Context::new(&SHA256);
    let mut bytes = 0;
    let mut told: Option<Instant> = None;
    while let Some(part) = next()? {
        bytes += part.len() as u64;
        if bytes > max {
            return Err(too_big(url, max));
        }
        hash.update(&part);
        to.write_all(&part).map_err(|error| cannot_write(&error))?;
        if told.is_none_or(|at| at.elapsed() >= PROGRESS_EVERY) {
            told = Some(Instant::now());
            progress(bytes, total);
        }
    }
    progress(bytes, total);
    Ok(Saved {
        bytes,
        sha256: crate::hex(hash.finish().as_ref()),
    })
}

/// `to` as a browser at `base` understands it. Only what a `Location` header holds in practice:
/// a whole address, one without its scheme, a path from the root, a path from here, or a query.
fn resolve(base: &str, to: &str) -> String {
    let whole = to.split_once(':').is_some_and(|(scheme, _)| {
        scheme.starts_with(|c: char| c.is_ascii_alphabetic())
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
    });
    if whole {
        return to.to_owned();
    }
    if to.starts_with("//") {
        return format!("https:{to}");
    }
    let base = base.split(['?', '#']).next().unwrap_or(base);
    let (scheme, rest) = base.split_once("://").unwrap_or(("https", base));
    let (name, path) = rest.split_once('/').unwrap_or((rest, ""));
    if to.starts_with('/') {
        return format!("{scheme}://{name}{to}");
    }
    if to.starts_with('?') {
        return format!("{scheme}://{name}/{path}{to}");
    }
    let folder = path
        .rsplit_once('/')
        .map_or(String::new(), |(folder, _)| format!("{folder}/"));
    format!("{scheme}://{name}/{folder}{to}")
}

/// The name to put in a sentence: `github.com`.
fn host(url: &str) -> String {
    let url = url.parse::<Uri>().ok();
    let name = url.as_ref().and_then(Uri::host).unwrap_or("The server");
    name.to_owned()
}

fn stopped() -> String {
    "Stopped.".to_owned()
}

fn too_big(url: &str, max: u64) -> String {
    let limit = if max >= 1_000_000 {
        format!("{} MB", max / 1_000_000)
    } else {
        format!("{max} bytes")
    };
    format!("{} sent more than the {limit} expected.", host(url))
}

fn broke_off(url: &str) -> String {
    format!("The connection to {} broke off. Try again.", host(url))
}

fn answered(url: &str, status: StatusCode) -> String {
    let host = host(url);
    match status.as_u16() {
        404 | 410 => format!("{host} does not have this file any more."),
        429 => format!("{host} is asked too often right now. Try again later."),
        code @ 500.. => format!("{host} has a problem (error {code}). Try again later."),
        code => format!("{host} refused the request (error {code})."),
    }
}

pub(crate) fn cannot_write(error: &io::Error) -> String {
    match error.kind() {
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => {
            "The disk is full. Free some space and try again.".to_owned()
        }
        ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => {
            "Unmuze may not write to this folder.".to_owned()
        }
        _ => format!("The file could not be written: {error}."),
    }
}

fn explain(url: &str, error: &ureq::Error) -> String {
    use ureq::Error;
    let host = host(url);
    match error {
        Error::HostNotFound | Error::Timeout(Timeout::Resolve) => {
            format!("{host} could not be found. Check the internet connection.")
        }
        Error::ConnectionFailed | Error::Timeout(Timeout::Connect) => unreachable_host(&host),
        Error::Timeout(_) => silent(&host),
        Error::RequireHttpsOnly(_) => {
            format!("{host} redirects to an address that is not secure.")
        }
        Error::TooManyRedirects | Error::RedirectFailed => {
            format!("{host} redirects in circles.")
        }
        Error::LargeResponseHeader(..) | Error::Protocol(_) | Error::Http(_) => {
            format!("{host} sent an answer that makes no sense.")
        }
        Error::BadUri(_) => "This address cannot be read.".to_owned(),
        Error::ConnectProxyFailed(_) | Error::InvalidProxyUrl => {
            "The proxy refused the connection. Check the proxy settings of the system.".to_owned()
        }
        Error::Tls(_) | Error::Rustls(_) => insecure(&host),
        Error::Io(error) => match error.kind() {
            _ if is_verdict(error) => insecure(&host),
            ErrorKind::TimedOut | ErrorKind::WouldBlock => silent(&host),
            ErrorKind::ConnectionRefused
            | ErrorKind::NetworkUnreachable
            | ErrorKind::HostUnreachable => unreachable_host(&host),
            _ => broke_off(url),
        },
        _ => broke_off(url),
    }
}

/// rustls hands its verdict on a certificate through an io error.
fn is_verdict(error: &io::Error) -> bool {
    error
        .get_ref()
        .is_some_and(<dyn std::error::Error + Send + Sync>::is::<rustls::Error>)
}

fn unreachable_host(host: &str) -> String {
    format!("{host} could not be reached. Check the internet connection.")
}

fn silent(host: &str) -> String {
    format!("{host} stopped answering. Try again.")
}

fn insecure(host: &str) -> String {
    format!("The connection to {host} is not secure, so it was closed.")
}

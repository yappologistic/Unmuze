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
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use ring::digest::{Context, SHA256};
use ureq::config::Config;
use ureq::http::{StatusCode, Uri, header};
use ureq::tls::{RootCerts, TlsConfig};
use ureq::unversioned::resolver::DefaultResolver;
use ureq::unversioned::transport::{ConnectionDetails, Connector, DefaultConnector, NextTimeout};
use ureq::{Agent, Proxy, Timeout};

const CONNECT: Duration = Duration::from_secs(15);
/// How long the first of several addresses has to itself. A network may offer IPv6 and lose all
/// that goes there, and ureq would wait ten of the fifteen seconds for it.
const FIRST: Duration = Duration::from_secs(1);
/// The longest wait for a server that says nothing.
const STALL: Duration = Duration::from_secs(30);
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
    wake: SyncSender<Result<Step>>,
}

impl Cancel {
    pub fn cancel(&self) {
        self.0.asked.store(true, Ordering::SeqCst);
        let fetch = self.fetch().take();
        if let Some(fetch) = fetch {
            // With no room left the other side is awake already.
            let _ = fetch.wake.try_send(Err(stopped()));
            fetch.agent.shutdown();
        }
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.asked.load(Ordering::SeqCst)
    }

    /// False when it was cancelled before the fetch began.
    fn watch(&self, fetch: Fetch) -> bool {
        *self.fetch() = Some(fetch);
        !self.is_cancelled()
    }

    fn fetch(&self) -> MutexGuard<'_, Option<Fetch>> {
        self.0.fetch.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// What the reading thread hands over. An error ends an answer at any point.
#[derive(Debug)]
enum Step {
    /// Comes once, first.
    Head(Head),
    /// An empty one is the end.
    Part(Vec<u8>),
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
    steps: Receiver<Result<Step>>,
    cancel: &'a Cancel,
    url: &'a str,
    /// The most bytes that may come, and those that have.
    max: u64,
    bytes: u64,
}

impl Parts<'_> {
    fn step(&self) -> Result<Step> {
        // `Cancel` holds a sender as long as the fetch lasts, so this ends by a step.
        let step = self.steps.recv();
        if self.cancel.is_cancelled() {
            return Err(stopped());
        }
        step.unwrap_or_else(|_| Err(stopped()))
    }

    /// The next part, or nothing at the end.
    fn next(&mut self) -> Result<Option<Vec<u8>>> {
        let Step::Part(part) = self.step()? else {
            return Err(broke_off(self.url));
        };
        self.bytes += part.len() as u64;
        if self.bytes > self.max {
            return Err(too_big(self.url, self.max));
        }
        Ok(Some(part).filter(|part| !part.is_empty()))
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
                // Also when the server drips.
                .timeout_recv_response(Some(stall * 2))
        };
        let texts = config().timeout_global(Some(stall * 2)).build();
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
        let (head, mut parts) = ask(agent, url, max_bytes, cancel)?;
        if head.status != StatusCode::OK {
            return Err(answered(url, head.status));
        }
        if head.total > max_bytes {
            return Err(too_big(url, max_bytes));
        }
        let mut file = File::create(dest).map_err(|error| cannot_write(&error))?;
        let mut told = |bytes| progress(bytes, head.total);
        let saved = copy(|| parts.next(), &mut file, &mut told).and_then(|saved| {
            let synced = file.sync_all().map(|()| saved);
            synced.map_err(|error| cannot_write(&error))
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
        let (head, _) = ask(agent, url, 0, cancel)?;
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
        // A proxy makes the connection itself, in its own time.
        let turns = turns(&details.addrs).filter(|_| details.config.proxy().is_none());
        let Some((first, rest)) = turns else {
            return self.0.connect(details, chained);
        };
        let over = |to: &[SocketAddr], after| {
            let mut addrs = details.resolver.empty();
            for addr in to {
                addrs.push(*addr);
            }
            let timeout = NextTimeout {
                after,
                ..details.timeout
            };
            let details = ConnectionDetails {
                addrs,
                timeout,
                current_time: Arc::clone(&details.current_time),
                run_connector: Arc::clone(&details.run_connector),
                register_shutdown: Arc::clone(&details.register_shutdown),
                ..*details
            };
            self.0.connect(&details, chained)
        };
        over(&[first], details.timeout.after.min(FIRST.into()))
            .or_else(|_| over(&rest, details.timeout.after))
    }
}

/// The address to try alone, and the order after that: the other family, and the first once more
/// at the end, in case it is only far away.
fn turns(addrs: &[SocketAddr]) -> Option<(SocketAddr, Vec<SocketAddr>)> {
    let (first, others) = addrs
        .split_first()
        .filter(|(_, others)| !others.is_empty())?;
    let mut rest = [others, &[*first]].concat();
    rest.sort_by_key(|addr| addr.is_ipv4() == first.is_ipv4());
    Some((*first, rest))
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
        if self.proxy.as_ref() == Some(details.uri) || is_outside(details.uri, &details.addrs) {
            Ok(chained)
        } else {
            Err(ureq::Error::HostNotFound)
        }
    }
}

fn is_outside(uri: &Uri, leads_to: &[SocketAddr]) -> bool {
    uri.host().is_some_and(is_public_name) && leads_to.iter().all(|addr| is_public(addr.ip()))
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
            // The ways to carry an IPv4 address: mapped, NAT64 of phone networks, and 6to4.
            [0, 0, 0, 0, 0, 0xffff, high, low]
            | [0x64, 0xff9b, 0, 0, 0, 0, high, low]
            | [0x2002, high, low, ..] => Ipv4Addr::from(u32::from(high) << 16 | u32::from(low)),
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
fn ask<'a>(agent: Agent, url: &'a str, max: u64, cancel: &'a Cancel) -> Result<(Head, Parts<'a>)> {
    let address = checked(url)?.to_owned();
    let (tell, steps) = sync_channel(AHEAD);
    if !cancel.watch(Fetch {
        agent: agent.clone(),
        wake: tell.clone(),
    }) {
        return Err(stopped());
    }
    let parts = Parts {
        steps,
        cancel,
        url,
        max,
        bytes: 0,
    };
    let reading = thread::Builder::new()
        .name("fetch".to_owned())
        .spawn(move || {
            if let Err(error) = read(&agent, &address, &tell) {
                // Nobody listens any more after a cancel or an error on the other side.
                let _ = tell.send(Err(explain(&address, &error)));
            }
        });
    reading.map_err(|error| format!("The system has no room for another task: {error}."))?;
    match parts.step()? {
        Step::Head(head) => Ok((head, parts)),
        Step::Part(_) => Err(broke_off(url)),
    }
}

/// On the reading thread. A part that nobody takes ends it.
fn read(
    agent: &Agent,
    url: &str,
    tell: &SyncSender<Result<Step>>,
) -> std::result::Result<(), ureq::Error> {
    let response = agent.get(url).call()?;
    let location = response.headers().get(header::LOCATION);
    let head = Head {
        status: response.status(),
        total: response.body().content_length().unwrap_or(0),
        location: location.map(|to| to.as_bytes().to_vec()),
    };
    let mut wanted = tell.send(Ok(Step::Head(head))).is_ok();
    // Without a limit: whoever takes the parts counts them.
    let mut body = response.into_body().into_reader();
    while wanted {
        let mut part = vec![0; CHUNK];
        let got = body.read(&mut part)?;
        part.truncate(got);
        wanted = tell.send(Ok(Step::Part(part))).is_ok() && got > 0;
    }
    Ok(())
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
    let (head, mut parts) = ask(agent, url, max, cancel)?;
    let mut body = Vec::new();
    while let Some(part) = parts.next()? {
        body.extend_from_slice(&part);
    }
    Ok((head.status, body))
}

fn copy(
    mut next: impl FnMut() -> Result<Option<Vec<u8>>>,
    to: &mut impl Write,
    progress: &mut dyn FnMut(u64),
) -> Result<Saved> {
    let mut hash = Context::new(&SHA256);
    let mut bytes = 0;
    let mut told: Option<Instant> = None;
    while let Some(part) = next()? {
        bytes += part.len() as u64;
        hash.update(&part);
        to.write_all(&part).map_err(|error| cannot_write(&error))?;
        if told.is_none_or(|at| at.elapsed() >= PROGRESS_EVERY) {
            told = Some(Instant::now());
            progress(bytes);
        }
    }
    progress(bytes);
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
        Error::Io(error) if is_verdict(error) => insecure(&host),
        Error::Io(error) => match error.kind() {
            ErrorKind::TimedOut | ErrorKind::WouldBlock => silent(&host),
            ErrorKind::ConnectionRefused
            | ErrorKind::NetworkUnreachable
            | ErrorKind::NetworkDown
            | ErrorKind::HostUnreachable
            | ErrorKind::AddrNotAvailable => unreachable_host(&host),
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

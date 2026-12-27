//! Against a TLS server on this machine, with a certificate authority made for the test.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::thread;

use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use rustls::{ServerConfig, ServerConnection, StreamOwned};
use ureq::tls::Certificate;

use super::*;

type Tls = StreamOwned<ServerConnection, TcpStream>;

struct Server {
    port: u16,
    client: Client,
    roots: Vec<Certificate<'static>>,
    /// The first line of every request.
    asked: Receiver<String>,
}

const STALL: Duration = Duration::from_millis(400);

impl Server {
    /// Answers each connection by `reply(path, stream)`, then closes it.
    fn start(reply: impl Fn(&str, &mut Tls) -> io::Result<()> + Send + Sync + 'static) -> Self {
        let mut ca = rcgen::CertificateParams::new(Vec::new()).unwrap();
        ca.is_ca = rcgen::IsCa::Ca(rcgen::BasicConstraints::Unconstrained);
        let ca_key = rcgen::KeyPair::generate().unwrap();
        let ca_cert = ca.self_signed(&ca_key).unwrap();
        let issuer = rcgen::Issuer::new(ca, ca_key);
        let key = rcgen::KeyPair::generate().unwrap();
        let cert =
            rcgen::CertificateParams::new(vec!["localhost".to_owned(), "pictures.test".to_owned()])
                .unwrap()
                .signed_by(&key, &issuer)
                .unwrap();
        let config = ServerConfig::builder_with_provider(Arc::new(crypto()))
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(
                vec![CertificateDer::from(cert.der().to_vec())],
                PrivateKeyDer::try_from(key.serialize_der()).unwrap(),
            )
            .unwrap();
        let config = Arc::new(config);
        // On the address that a client tries first. On Windows that is `::1`, and there a refusal
        // takes longer than the short limits of these tests.
        let listener = TcpListener::bind("localhost:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let (tell, asked) = channel();
        let reply = Arc::new(reply);
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (config, reply, tell) = (Arc::clone(&config), Arc::clone(&reply), tell.clone());
                thread::spawn(move || {
                    let mut tls = StreamOwned::new(ServerConnection::new(config).unwrap(), stream);
                    let mut request = BufReader::new(&mut tls);
                    let mut first = String::new();
                    request.read_line(&mut first)?;
                    let mut line = String::new();
                    while request.read_line(&mut line)? > 2 {
                        line.clear();
                    }
                    let first = first.trim().to_owned();
                    let path = first.split(' ').nth(1).unwrap_or("").to_owned();
                    let _ = tell.send(first);
                    reply(&path, &mut tls)?;
                    tls.conn.send_close_notify();
                    tls.flush()
                });
            }
        });
        let roots = vec![Certificate::from_der(ca_cert.der()).to_owned()];
        let client = Client::build(RootCerts::from(roots.clone()), None, STALL, STALL);
        Self {
            port,
            client,
            roots,
            asked,
        }
    }

    fn url(&self, path: &str) -> String {
        format!("https://localhost:{}{path}", self.port)
    }

    fn file(&self, path: &str, dest: &Path, max: u64) -> Result<Saved> {
        self.client.fetch_file(
            &self.url(path),
            dest,
            max,
            &Cancel::default(),
            &mut |_, _| (),
        )
    }

    fn text(&self, path: &str, max: u64) -> Result<Text> {
        self.client
            .fetch_text(&self.url(path), max, &Cancel::default())
    }
}

fn body(tls: &mut Tls, status: &str, headers: &str, body: &[u8]) -> io::Result<()> {
    write!(
        tls,
        "HTTP/1.1 {status}\r\n{headers}Content-Length: {}\r\n\r\n",
        body.len()
    )?;
    tls.write_all(body)
}

fn dest(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("unmuze-net-{}-{name}", std::process::id()));
    let _ = fs::remove_file(&path);
    path
}

fn sum(bytes: &[u8]) -> String {
    crate::hex(&crate::sha256(bytes))
}

#[test]
fn a_file_arrives_whole_with_its_hash_and_progress() {
    let bytes: Vec<u8> = (0..3_000_000_u32).map(|n| (n % 251) as u8).collect();
    let sent = bytes.clone();
    let server = Server::start(move |_, tls| body(tls, "200 OK", "", &sent));
    let dest = dest("whole");
    fs::write(&dest, vec![7; 4_000_000]).unwrap();
    let mut steps = Vec::new();
    let saved = server
        .client
        .fetch_file(
            &server.url("/f"),
            &dest,
            3_000_000,
            &Cancel::default(),
            &mut |got, all| {
                steps.push((got, all));
            },
        )
        .unwrap();
    assert_eq!(
        saved,
        Saved {
            bytes: 3_000_000,
            sha256: sum(&bytes)
        }
    );
    assert_eq!(fs::read(&dest).unwrap(), bytes);
    assert_eq!(steps.last(), Some(&(3_000_000, 3_000_000)));
    assert!(steps.is_sorted());
    fs::remove_file(dest).unwrap();
}

#[test]
fn progress_comes_at_most_ten_times_a_second() {
    let server = Server::start(|_, tls| {
        write!(tls, "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n")?;
        for _ in 0..100 {
            tls.write_all(b"some bytes")?;
            tls.flush()?;
            thread::sleep(Duration::from_millis(5));
        }
        Ok(())
    });
    let dest = dest("steps");
    let begin = Instant::now();
    let mut steps = Vec::new();
    let mut progress = |got, all| steps.push((got, all));
    let cancel = Cancel::default();
    server
        .client
        .fetch_file(&server.url("/"), &dest, 5000, &cancel, &mut progress)
        .unwrap();
    let most = begin.elapsed().as_millis() / 100 + 2;
    assert!(
        steps.len() > 2 && steps.len() as u128 <= most,
        "{} steps, {most} at most",
        steps.len()
    );
    assert_eq!(steps.last(), Some(&(1000, 0)));
    fs::remove_file(dest).unwrap();
}

/// Reading the certificates of the system takes longer than all else in a short request, so it
/// happens once. What a server gives for a quicker return is kept in the same place, so one that
/// knows the client again shows that no request set up its own.
#[test]
fn every_kind_of_request_uses_the_same_certificates() {
    let server = Server::start(|_, tls| {
        let again = tls.conn.handshake_kind() == Some(rustls::HandshakeKind::Resumed);
        body(tls, "200 OK", "", if again { b"again" } else { b"first" })
    });
    let first = server.client.redirect(&server.url("/"), &Cancel::default());
    assert_eq!(first, Ok(None));
    assert_eq!(server.text("/", 5).unwrap().body, "again");
    let dest = dest("again");
    assert_eq!(server.file("/", &dest, 5).unwrap().sha256, sum(b"again"));
    fs::remove_file(dest).unwrap();
}

/// Every way a body can go wrong ends in words, and with no file.
#[test]
fn a_damaged_download_leaves_no_file() {
    let server = Server::start(|path, tls| match path {
        "/short" => {
            write!(tls, "HTTP/1.1 200 OK\r\nContent-Length: 1000\r\n\r\n")?;
            tls.write_all(&[1; 400])
        }
        "/cut-chunks" => {
            write!(
                tls,
                "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n100\r\nabc"
            )
        }
        // It is not waited for.
        "/said-too-big" => write!(tls, "HTTP/1.1 200 OK\r\nContent-Length: 1001\r\n\r\n"),
        "/is-too-big" => {
            write!(tls, "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n")?;
            for _ in 0..11 {
                write!(tls, "64\r\n{}\r\n", "x".repeat(100))?;
            }
            write!(tls, "0\r\n\r\n")
        }
        "/stalls" => {
            write!(tls, "HTTP/1.1 200 OK\r\nContent-Length: 1000\r\n\r\nabc")?;
            tls.flush()?;
            thread::sleep(STALL * 4);
            Ok(())
        }
        "/gone" => body(tls, "404 Not Found", "", b"no"),
        "/broken" => body(tls, "503 Service Unavailable", "", b"no"),
        "/part" => body(tls, "206 Partial Content", "", b"no"),
        _ => Ok(()),
    });
    for (path, words) in [
        ("/short", "broke off"),
        ("/cut-chunks", "broke off"),
        ("/said-too-big", "more than the 1000 bytes"),
        ("/is-too-big", "more than the 1000 bytes"),
        ("/stalls", "stopped answering"),
        ("/gone", "does not have this file"),
        ("/broken", "error 503"),
        ("/part", "error 206"),
        ("/says-nothing", "localhost"),
    ] {
        let dest = dest(&path.replace('/', "damaged-"));
        let error = server.file(path, &dest, 1000).unwrap_err();
        assert!(error.contains(words), "{path}: {error}");
        assert!(!dest.exists(), "{path}");
    }
}

#[test]
fn a_header_without_an_end_is_refused() {
    let server = Server::start(|_, tls| {
        write!(tls, "HTTP/1.1 200 OK\r\n")?;
        for n in 0..200_000 {
            write!(tls, "X-{n}: {}\r\n", "y".repeat(100))?;
        }
        Ok(())
    });
    let begin = Instant::now();
    let error = server.text("/", 1000).unwrap_err();
    assert!(error.contains("localhost"), "{error}");
    assert!(begin.elapsed() < Duration::from_secs(5));
}

#[test]
fn cancel_ends_a_waiting_fetch_at_once() {
    let (hung_up, ended) = channel();
    let server = Server::start(move |_, tls| {
        write!(tls, "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\nabc")?;
        tls.flush()?;
        // Until the client hangs up, which is at once and not when it is tired of waiting.
        let _ = tls.read(&mut [0]);
        let _ = hung_up.send(());
        Ok(())
    });
    // Longer than the test may take, so only the cancel can end it.
    let roots = RootCerts::from(server.roots.clone());
    let client = Client::build(roots, None, CONNECT, Duration::from_secs(20));
    let (dest, url, cancel) = (dest("cancel"), server.url("/"), Cancel::default());
    let begin = Instant::now();
    let error = thread::scope(|scope| {
        let fetch = scope.spawn(|| client.fetch_file(&url, &dest, 1000, &cancel, &mut |_, _| ()));
        server.asked.recv().unwrap();
        thread::sleep(Duration::from_millis(100));
        cancel.cancel();
        fetch.join().unwrap().unwrap_err()
    });
    assert_eq!(error, "Stopped.");
    ended.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(begin.elapsed() < Duration::from_secs(5));
    assert!(!dest.exists());

    let error = client.fetch_text(&url, 10, &cancel).unwrap_err();
    assert_eq!(error, "Stopped.", "a cancel before the start counts too");
    assert!(server.asked.try_recv().is_err());
}

#[test]
fn cancel_ends_a_fast_fetch_that_is_ahead_of_the_disk() {
    // All of it is there before the cancel, so nothing is left to break off.
    let server = Server::start(|_, tls| body(tls, "200 OK", "", &vec![7; 200_000]));
    let (dest, cancel) = (dest("ahead"), Cancel::default());
    let mut slow_disk = |_, _| {
        thread::sleep(Duration::from_millis(200));
        cancel.cancel();
    };
    let url = server.url("/");
    let fetch = server
        .client
        .fetch_file(&url, &dest, 1_000_000, &cancel, &mut slow_disk);
    assert_eq!(fetch.unwrap_err(), "Stopped.");
    assert!(!dest.exists());
}

/// Whoever waits is woken by the cancel itself. Nothing else ends a connection that is being made.
#[test]
fn cancel_wakes_whoever_waits() {
    let (wake, steps) = sync_channel(AHEAD);
    let client = Client::build(RootCerts::from(Vec::new()), None, CONNECT, CONNECT);
    let agent = client.pictures;
    let cancel = Cancel::default();
    assert!(cancel.watch(Fetch { agent, wake }));
    cancel.cancel();
    assert!(matches!(steps.try_recv(), Ok(Err(_))));
}

/// Never silent for long, and never done.
#[test]
fn a_server_that_drips_holds_nobody() {
    let server = Server::start(|path, tls| {
        write!(tls, "HTTP/1.1 200 OK\r\nConnection: close\r\n")?;
        write!(tls, "{}", if path == "/body" { "\r\n" } else { "X-Head: " })?;
        for _ in 0..100 {
            tls.write_all(b"x")?;
            tls.flush()?;
            thread::sleep(STALL / 4);
        }
        Ok(())
    });
    let begin = Instant::now();
    let error = server.text("/body", 1000).unwrap_err();
    assert!(error.contains("stopped answering"), "{error}");
    let error = server.file("/head", &dest("drips"), 1000).unwrap_err();
    assert!(error.contains("stopped answering"), "{error}");
    // Each would last ten seconds.
    assert!(begin.elapsed() < Duration::from_secs(8));
}

#[test]
fn the_other_family_comes_after_the_first_address() {
    let at = |addrs: &str| -> Vec<SocketAddr> {
        let addrs = addrs.split(' ').filter(|addr| !addr.is_empty());
        addrs.map(|addr| addr.parse().unwrap()).collect()
    };
    let turns = |addrs: &str| turns(&at(addrs)).map(|(first, rest)| (vec![first], rest));
    let four = "1.1.1.1:443 1.1.1.2:443";
    let six = "[2606::1]:443 [2606::2]:443";
    assert_eq!(
        turns(&format!("{six} {four}")),
        Some((
            at("[2606::1]:443"),
            at(&format!("{four} [2606::2]:443 [2606::1]:443"))
        ))
    );
    assert_eq!(
        turns(four),
        Some((at("1.1.1.1:443"), at("1.1.1.2:443 1.1.1.1:443")))
    );
    assert_eq!(turns("1.1.1.1:443"), None);
    assert_eq!(turns(""), None);
}

/// Gives these addresses for every name.
#[cfg(target_os = "linux")]
#[derive(Debug)]
struct Leads(Vec<SocketAddr>);

#[cfg(target_os = "linux")]
impl ureq::unversioned::resolver::Resolver for Leads {
    fn resolve(
        &self,
        _: &Uri,
        _: &Config,
        _: NextTimeout,
    ) -> std::result::Result<ureq::unversioned::resolver::ResolvedSocketAddrs, ureq::Error> {
        let mut all = self.empty();
        for addr in &self.0 {
            all.push(*addr);
        }
        Ok(all)
    }
}

/// An address that loses all that is sent to it, as broken IPv6 does.
#[cfg(target_os = "linux")]
#[test]
fn an_address_that_never_answers_costs_a_second() {
    use std::os::fd::AsRawFd;

    let silent = TcpListener::bind("127.0.0.1:0").unwrap();
    #[expect(
        unsafe_code,
        reason = "the standard library has no word for a full queue"
    )]
    // SAFETY: the socket is open and listens already. Only the length of its queue changes.
    let shorter = unsafe { libc::listen(silent.as_raw_fd(), 0) };
    assert_eq!(shorter, 0);
    let lost = silent.local_addr().unwrap();
    let wait = Duration::from_millis(100);
    let _full: Vec<TcpStream> =
        std::iter::from_fn(|| TcpStream::connect_timeout(&lost, wait).ok()).collect();

    let server = Server::start(|_, tls| body(tls, "200 OK", "", b"hello"));
    let there = std::net::ToSocketAddrs::to_socket_addrs(&("localhost", server.port));
    let there = there.unwrap().next().unwrap();
    let roots = RootCerts::from(server.roots.clone());
    let client = Client::build(roots, None, CONNECT, CONNECT);
    for (addrs, longest) in [(vec![there, lost], 900), (vec![lost, there], 5000)] {
        let agent = Agent::with_parts(client.texts.clone(), client.connector.clone(), Leads(addrs));
        let begin = Instant::now();
        let (status, _) = small(agent, &server.url("/"), 10, &Cancel::default()).unwrap();
        assert_eq!(status, 200);
        assert!(begin.elapsed() < Duration::from_millis(longest));
    }
}

/// Accepts and never answers: neither the handshake nor anything else gets anywhere.
#[test]
fn cancel_ends_a_fetch_that_is_not_connected_yet() {
    let silent = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("https://{}/", silent.local_addr().unwrap());
    let client = Client::build(RootCerts::from(Vec::new()), None, CONNECT, CONNECT);
    let cancel = Cancel::default();
    let begin = Instant::now();
    let error = thread::scope(|scope| {
        let fetch = scope.spawn(|| client.redirect(&url, &cancel));
        let _held = silent.accept().unwrap();
        cancel.cancel();
        fetch.join().unwrap().unwrap_err()
    });
    assert_eq!(error, "Stopped.");
    assert!(begin.elapsed() < Duration::from_secs(5));
}

#[test]
fn only_https_is_followed() {
    let server = Server::start(|path, tls| match path {
        "/plain" => body(tls, "302 Found", "Location: http://localhost:1/x\r\n", b""),
        "/file" => body(tls, "302 Found", "Location: file:///etc/passwd\r\n", b""),
        "/loop" => body(tls, "302 Found", "Location: /loop\r\n", b""),
        "/hop" => body(tls, "302 Found", "Location: /end\r\n", b""),
        _ => body(tls, "200 OK", "", b"end"),
    });
    assert_eq!(
        server.text("/hop", 10).unwrap(),
        Text {
            status: 200,
            body: "end".into()
        }
    );
    let error = server.text("/plain", 10).unwrap_err();
    assert!(error.contains("not secure"), "{error}");
    // Another scheme is taken for a path on the same server, which is just as safe.
    assert_eq!(server.text("/file", 10).unwrap().body, "end");
    assert!(
        server
            .asked
            .try_iter()
            .any(|line| line == "GET /file:///etc/passwd HTTP/1.1")
    );
    let error = server.text("/loop", 10).unwrap_err();
    assert!(error.contains("in circles"), "{error}");
    let loops = server
        .asked
        .try_iter()
        .filter(|line| line.contains("/loop"))
        .count();
    assert_eq!(loops, MAX_REDIRECTS as usize + 1);

    for url in [
        "http://localhost/",
        "ftp://localhost/",
        "localhost",
        "",
        "file:///etc/passwd",
        "ｈttps://a",
    ] {
        let error = server
            .client
            .fetch_text(url, 10, &Cancel::default())
            .unwrap_err();
        assert!(error.contains("https"), "{url}: {error}");
    }
}

#[test]
fn a_redirect_is_told_and_not_followed() {
    let server = Server::start(|path, tls| match path {
        "/a/short?x=/y" => body(tls, "301 Moved", "Location: ../long?z=1\r\n", b"moved"),
        "/plain" => body(tls, "302 Found", "Location: http://elsewhere/x\r\n", b""),
        "/created" => body(tls, "201 Created", "Location: /new\r\n", b""),
        _ => body(tls, "200 OK", "", b"end"),
    });
    let ask = |path: &str| {
        server
            .client
            .redirect(&server.url(path), &Cancel::default())
            .unwrap()
    };
    let long = server.url("/a/../long?z=1");
    assert_eq!(ask("/a/short?x=/y"), Some(long));
    assert_eq!(ask("/plain").as_deref(), Some("http://elsewhere/x"));
    assert_eq!(ask("/created"), None);
    assert_eq!(ask("/end"), None);
    assert_eq!(server.asked.try_iter().count(), 4);
}

#[test]
fn a_small_text_stays_small() {
    let server = Server::start(|path, tls| match path {
        "/binary" => body(tls, "200 OK", "", b"\xff\xfe\x00"),
        "/error" => body(tls, "403 Forbidden", "", b"why"),
        _ => {
            write!(tls, "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n")?;
            tls.write_all(&[b'x'; 5000])
        }
    });
    assert_eq!(server.text("/", 5000).unwrap().body.len(), 5000);
    assert!(server.text("/", 4999).is_err());
    assert!(server.text("/binary", 10).is_err());
    assert_eq!(
        server.text("/error", 10).unwrap(),
        Text {
            status: 403,
            body: "why".into()
        }
    );
}

/// A CONNECT proxy that sends everything to one port here. Gives its own port and what it was
/// asked for.
fn proxy(to: u16) -> (u16, Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let (tell, asked) = channel();
    thread::spawn(move || {
        for mut near in listener.incoming().flatten() {
            let mut request = BufReader::new(near.try_clone().unwrap());
            let mut line = String::new();
            request.read_line(&mut line).unwrap();
            let _ = tell.send(line.split(' ').nth(1).unwrap().to_owned());
            while request.read_line(&mut line).unwrap() > 2 {}
            let mut far = TcpStream::connect(("localhost", to)).unwrap();
            near.write_all(b"HTTP/1.1 200 OK\r\n\r\n").unwrap();
            let (mut from, mut into) = (far.try_clone().unwrap(), near.try_clone().unwrap());
            thread::spawn(move || io::copy(&mut from, &mut into));
            thread::spawn(move || io::copy(&mut near, &mut far));
        }
    });
    (port, asked)
}

#[test]
fn a_picture_comes_from_the_internet_or_not_at_all() {
    let server = Server::start(|path, tls| match path {
        "/to-localhost" => body(tls, "302 Found", "Location: https://localhost/x\r\n", b""),
        "/to-router" => body(tls, "302 Found", "Location: https://192.168.1.1/x\r\n", b""),
        "/error" => body(tls, "403 Forbidden", "", b"why"),
        _ => body(tls, "200 OK", "", b"picture"),
    });
    server.client.fetch_bytes(&server.url("/"), 10).unwrap_err();
    assert!(server.asked.try_recv().is_err(), "it must not be asked");

    // Behind a proxy on this computer, which may be used itself.
    let (port, asked) = proxy(server.port);
    let through = Proxy::new(&format!("http://127.0.0.1:{port}")).unwrap();
    let roots = RootCerts::from(server.roots.clone());
    let client = Client::build(roots, Some(&through), STALL, STALL);
    let fetch = |path: &str| client.fetch_bytes(&format!("https://pictures.test{path}"), 10);
    assert_eq!(fetch("/").unwrap(), b"picture");
    for path in ["/to-localhost", "/to-router", "/error"] {
        fetch(path).unwrap_err();
    }
    assert!(asked.try_iter().all(|to| to == "pictures.test:443"));
}

#[test]
fn the_public_internet_is_known_by_its_addresses() {
    for public in [
        "a.b",
        "i.ytimg.com",
        "a.b.",
        "198.18.0.7",
        "[2606:4700::1111]",
    ] {
        assert!(is_public_name(public), "{public}");
    }
    for private in [
        "",
        ".",
        "localhost",
        "LOCALHOST.",
        "a.localhost",
        "router",
        "2130706433",
        "0x7f.1",
        "127.1",
        "[::1]",
        "::",
        "fe80::1",
        "fd00::1",
        "ff02::1",
    ] {
        assert!(!is_public_name(private), "{private}");
    }
}

/// A name is not enough: it may lead home, and one of its addresses is one too many.
#[test]
fn a_public_name_that_leads_home_is_refused() {
    let uri = Uri::from_static("https://a.b/c");
    let at = |addrs: &[&str]| -> Vec<SocketAddr> {
        addrs.iter().map(|addr| addr.parse().unwrap()).collect()
    };
    assert!(is_outside(
        &uri,
        &at(&["1.1.1.1:443", "[2606:4700::1]:443"])
    ));
    assert!(!is_outside(&uri, &at(&["1.1.1.1:443", "192.168.1.1:443"])));
    assert!(!is_outside(&uri, &at(&["[::1]:443"])));
    assert!(!is_outside(
        &Uri::from_static("https://localhost/"),
        &at(&["1.1.1.1:443"])
    ));
}

/// Random addresses against the list of the special ones, written down a second time as IANA does:
/// <https://www.iana.org/assignments/iana-ipv4-special-registry>
#[test]
fn no_address_of_a_private_network_is_public() {
    let special = [
        ([0, 0, 0, 0], 8),
        ([10, 0, 0, 0], 8),
        ([100, 64, 0, 0], 10),
        ([127, 0, 0, 0], 8),
        ([169, 254, 0, 0], 16),
        ([172, 16, 0, 0], 12),
        ([192, 168, 0, 0], 16),
        ([224, 0, 0, 0], 4),
        ([240, 0, 0, 0], 4),
    ];
    let mut random = random();
    let check = |bits: u32| {
        let inside = |(start, length): &([u8; 4], u32)| {
            (bits ^ u32::from_be_bytes(*start)) >> (32 - length) == 0
        };
        let public = !special.iter().any(inside);
        let four = Ipv4Addr::from(bits);
        let [a, b, c, d] = four.octets();
        assert_eq!(is_public(four.into()), public, "{four}");
        for host in [
            format!("{four}"),
            format!("[::ffff:{four}]"),
            format!("[64:ff9b::{a:02x}{b:02x}:{c:02x}{d:02x}]"),
            format!("[2002:{a:02x}{b:02x}:{c:02x}{d:02x}::1]"),
        ] {
            assert_eq!(is_public_name(&host), public, "{host}");
        }
    };
    for (start, length) in special {
        // The first and the last address inside, and their neighbours outside.
        let first = u32::from_be_bytes(start);
        let last = first | u32::MAX >> length;
        for bits in [first, last, first.wrapping_sub(1), last.wrapping_add(1)] {
            check(bits);
        }
        for _ in 0..200 {
            check(first | low(random()) >> length);
        }
    }
    for _ in 0..2000 {
        check(low(random()));
    }
}

/// Numbers that look random and are the same every time.
fn random() -> impl FnMut() -> u64 {
    let mut state = 0x9e37_79b9_u64;
    move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    }
}

fn low(number: u64) -> u32 {
    u32::try_from(number & 0xffff_ffff).unwrap()
}

/// Whatever a server sends as an answer ends in a result: text no longer than allowed, or words.
#[test]
fn nonsense_from_a_server_ends_in_words() {
    const PIECES: [&[u8]; 14] = [
        b"HTTP/1.1 200 OK\r\n",
        b"HTTP/1.1 302 Found\r\n",
        b"HTTP/1.1 100 Continue\r\n\r\n",
        b"HTTP/9.9 abc\r\n",
        b"Content-Length: 5\r\n",
        b"Content-Length: 18446744073709551615\r\n",
        b"Content-Length: -1\r\n",
        b"Transfer-Encoding: chunked\r\n",
        b"Location: //\r\n",
        b"Location: \xff\xfe\r\n",
        b"\r\n",
        b"5\r\nhello\r\n",
        b"ffffffffffffffff\r\n",
        b"\0\xff: \n",
    ];
    let server = Server::start(|path, tls| {
        let mut state: usize = path.trim_start_matches('/').parse().unwrap();
        while state > 0 {
            tls.write_all(PIECES[state % PIECES.len()])?;
            state /= PIECES.len();
        }
        Ok(())
    });
    let (mut random, mut good) = (random(), 0);
    for _ in 0..100 {
        // A head that can be read, most often: a status, a header and the empty line.
        let digits = [
            random() % 3,
            3 + random() % 6,
            10,
            random() % 14,
            random() % 14,
        ];
        let number = digits.iter().rev().fold(0, |all, digit| all * 14 + digit);
        match server.text(&format!("/{number}"), 8) {
            Ok(text) => {
                assert!(text.body.len() <= 8);
                good += 1;
            }
            Err(words) => assert!(words.contains("localhost"), "{number}: {words}"),
        }
        let _ = server
            .client
            .redirect(&server.url(&format!("/{number}")), &Cancel::default());
    }
    assert!(good > 0);
}

#[test]
fn an_unknown_certificate_is_refused() {
    let server = Server::start(|_, tls| body(tls, "200 OK", "", b"secret"));
    let other = Server::start(|_, _| Ok(()));
    let error = other
        .client
        .fetch_text(&server.url("/"), 10, &Cancel::default())
        .unwrap_err();
    assert!(error.contains("not secure"), "{error}");
    assert!(
        server.asked.try_recv().is_err(),
        "the request must not be sent"
    );
}

#[test]
fn nobody_there() {
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let client = Client::build(RootCerts::from(Vec::new()), None, STALL, STALL);
    let url = format!("https://localhost:{port}/");
    let error = client.fetch_text(&url, 10, &Cancel::default()).unwrap_err();
    assert!(error.contains("could not be reached"), "{error}");
}

/// What no server here can bring about.
#[test]
fn every_failure_has_its_words() {
    use ureq::Error;
    let io = |kind: ErrorKind| Error::Io(kind.into());
    for (error, words) in [
        (Error::HostNotFound, "a.b could not be found"),
        (Error::Timeout(Timeout::Resolve), "a.b could not be found"),
        (Error::ConnectionFailed, "a.b could not be reached"),
        (Error::Timeout(Timeout::Connect), "a.b could not be reached"),
        (
            io(ErrorKind::NetworkUnreachable),
            "a.b could not be reached",
        ),
        (io(ErrorKind::NetworkDown), "a.b could not be reached"),
        (io(ErrorKind::AddrNotAvailable), "a.b could not be reached"),
        (Error::Timeout(Timeout::Global), "a.b stopped answering"),
        (io(ErrorKind::TimedOut), "a.b stopped answering"),
        (Error::LargeResponseHeader(9, 1), "makes no sense"),
        (Error::BadUri(String::new()), "cannot be read"),
        (Error::InvalidProxyUrl, "The proxy refused"),
        (Error::Tls("x"), "to a.b is not secure"),
        (io(ErrorKind::ConnectionReset), "to a.b broke off"),
    ] {
        let said = explain("https://a.b/c", &error);
        assert!(said.contains(words), "{error:?}: {said}");
    }
    let refused = cannot_write(&ErrorKind::PermissionDenied.into());
    assert!(refused.contains("may not write"), "{refused}");
}

/// A disk that fills up after `room` bytes.
struct FullDisk {
    room: usize,
}

impl Write for FullDisk {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.room == 0 {
            return Err(ErrorKind::StorageFull.into());
        }
        let written = bytes.len().min(self.room);
        self.room -= written;
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_full_disk_is_named() {
    let mut disk = FullDisk { room: 100_000 };
    let next = || Ok(Some(vec![1; 30_000]));
    let error = copy(next, &mut disk, &mut |_| ()).unwrap_err();
    assert!(error.contains("disk is full"), "{error}");
}

#[test]
fn a_folder_that_is_not_there_is_an_error() {
    let server = Server::start(|_, tls| body(tls, "200 OK", "", b"x"));
    assert!(server.file("/", &dest("no-folder").join("x"), 10).is_err());
}

#[test]
fn locations_resolve_like_in_a_browser() {
    for (base, to, end) in [
        ("https://a.b/c/d?e=/f#g", "h", "https://a.b/c/h"),
        ("https://a.b/c/d", "/h?i", "https://a.b/h?i"),
        ("https://a.b", "h", "https://a.b/h"),
        ("https://a.b?x=/y/z", "h", "https://a.b/h"),
        ("https://a.b/", "//c.d/e", "https://c.d/e"),
        ("https://a.b/", "HTTPS://c.d", "HTTPS://c.d"),
        ("https://a.b/c", "d?e=f:g", "https://a.b/d?e=f:g"),
        ("https://a.b/c", "intent:x", "intent:x"),
        ("https://a.b/c/d?e", "?f", "https://a.b/c/d?f"),
        ("https://a.b", "?f", "https://a.b/?f"),
    ] {
        assert_eq!(resolve(base, to), end, "{base} {to}");
    }
}

#[test]
fn hosts_are_short() {
    for (url, name) in [
        ("https://a.b/c@d", "a.b"),
        ("https://user:word@a.b:443?x", "a.b"),
        ("https://[::1]:443/x", "[::1]"),
        ("https://", "The server"),
    ] {
        assert_eq!(host(url), name);
    }
}

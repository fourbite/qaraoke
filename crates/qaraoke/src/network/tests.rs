//! With servers of their own on this computer. The names and addresses are made up, and a connector leads them there.

use std::{
    collections::HashMap,
    io::{Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    sync::{Mutex, MutexGuard, OnceLock, atomic::AtomicUsize},
    thread,
};

use rustls::{
    ServerConfig, ServerConnection, StreamOwned,
    pki_types::{CertificateDer, PrivateKeyDer, pem::PemObject},
};
use ureq::tls::Certificate;

use super::*;

const CERTIFICATE: &[u8] = include_bytes!("test_server.pem");
const KEY: &[u8] = include_bytes!("test_server.key");

/// Where the names lead. None of these computers is ever asked.
pub(crate) const API: &str = "93.184.215.14:443";
const NEWS: &str = "93.184.215.15:443";
pub(crate) const LAMP: &str = "192.168.7.20:80";

pub(crate) trait Stream: Read + Write + Send {}
impl<T: Read + Write + Send> Stream for T {}

pub(crate) type Talk = Box<dyn FnMut(&mut dyn Stream, &str) + Send>;

/// What a request had in it, without the name of the client and the like.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Heard {
    pub first_line: String,
    pub body: String,
}

/// A server, with what it has heard.
pub(crate) struct Server {
    at: SocketAddr,
    pub heard: Arc<Mutex<Vec<Heard>>>,
}

impl Server {
    /// It has a certificate when it `is_safe`, and answers each request with `talk`.
    pub fn talks(is_safe: bool, mut talk: Talk) -> Self {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let at = listener.local_addr().unwrap();
        let heard = Arc::<Mutex<Vec<Heard>>>::default();
        let all = heard.clone();
        thread::spawn(move || {
            for stream in listener.incoming() {
                let stream = stream.unwrap();
                let mut stream: Box<dyn Stream> = if is_safe {
                    let connection = ServerConnection::new(server_config()).unwrap();
                    Box::new(StreamOwned::new(connection, stream))
                } else {
                    Box::new(stream)
                };
                // One that goes away, as after a wrong certificate, has asked for nothing.
                let Some(asked) = read_request(&mut stream) else {
                    continue;
                };
                all.lock().unwrap().push(asked.clone());
                talk(&mut stream, &asked.first_line);
            }
        });
        Self { at, heard }
    }

    /// Gives each of these answers once, and after that the last one.
    pub fn with(is_safe: bool, answers: &[String]) -> Self {
        let mut answers = answers.to_vec();
        let talk = move |stream: &mut dyn Stream, _: &str| {
            let answer = answers[0].clone();
            if answers.len() > 1 {
                answers.remove(0);
            }
            let _ = stream.write_all(answer.as_bytes());
            let _ = stream.flush();
        };
        Self::talks(is_safe, Box::new(talk))
    }

    fn lines(&self) -> Vec<String> {
        let heard = self.heard.lock().unwrap();
        heard.iter().map(|one| one.first_line.clone()).collect()
    }
}

// What is deprecated about it is that it has nothing against the computers of tomorrow, as the client of the updates.
#[expect(deprecated)]
fn server_config() -> Arc<ServerConfig> {
    static CONFIG: OnceLock<Arc<ServerConfig>> = OnceLock::new();
    let config = CONFIG.get_or_init(|| {
        let certificate = CertificateDer::from_pem_slice(CERTIFICATE).unwrap();
        let key = PrivateKeyDer::from_pem_slice(KEY).unwrap();
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let config = ServerConfig::builder_with_provider(provider);
        let config = config.with_safe_default_protocol_versions().unwrap();
        let config = config.with_no_client_auth();
        Arc::new(config.with_single_cert(vec![certificate], key).unwrap())
    });
    config.clone()
}

fn read_request(from: &mut dyn Stream) -> Option<Heard> {
    let (mut head, mut byte) = (Vec::new(), [0]);
    while !head.ends_with(b"\r\n\r\n") {
        from.read_exact(&mut byte).ok()?;
        head.push(byte[0]);
    }
    let head = String::from_utf8(head).unwrap().to_lowercase();
    let length = head
        .lines()
        .find_map(|line| line.strip_prefix("content-length: "));
    let mut body = vec![0; length.map_or(0, |length| length.parse().unwrap())];
    from.read_exact(&mut body).ok()?;
    Some(Heard {
        first_line: head.lines().next().unwrap().to_owned(),
        body: String::from_utf8(body).unwrap(),
    })
}

pub(crate) fn ok(body: &str) -> String {
    let length = body.len();
    format!("HTTP/1.1 200 OK\r\nContent-Length: {length}\r\n\r\n{body}")
}

pub(crate) fn sent_on(status: u16, to: &str) -> String {
    format!("HTTP/1.1 {status} Away\r\nLocation: {to}\r\nContent-Length: 0\r\n\r\n")
}

/// The names and the addresses of a test.
#[derive(Default)]
pub(crate) struct World {
    /// What each look at a name gives. The last one stays.
    names: Mutex<HashMap<String, Vec<Vec<SocketAddr>>>>,
    /// The server behind an address.
    servers: HashMap<SocketAddr, SocketAddr>,
    looks: AtomicUsize,
    /// The addresses to which a connection was opened.
    dialed: Mutex<Vec<SocketAddr>>,
}

impl World {
    pub fn name(self, name: &str, looks: &[&[&str]]) -> Self {
        let parse = |addresses: &&[&str]| {
            let addresses = addresses.iter().map(|one| one.parse().unwrap());
            addresses.collect()
        };
        let looks = looks.iter().map(parse).collect();
        self.names.lock().unwrap().insert(name.to_owned(), looks);
        self
    }

    pub fn server(mut self, address: &str, server: &Server) -> Self {
        self.servers.insert(address.parse().unwrap(), server.at);
        self
    }

    pub fn network(self: &Arc<Self>) -> Network {
        let roots = RootCerts::from(vec![Certificate::from_pem(CERTIFICATE).unwrap()]);
        Network {
            look_up: Arc::new(Made(self.clone())),
            look_nearby: Arc::new(|| Ok(Nearby::alone_at(Ipv4Addr::new(192, 168, 7, 5)))),
            connect: Arc::new(Made(self.clone())),
            roots,
            // Long enough for a busy computer. Nobody waits for it in vain.
            patience: Duration::from_secs(60),
        }
    }

    /// Nobody gets an answer for a name until this is dropped.
    pub fn hold_names(&self) -> MutexGuard<'_, impl Sized> {
        self.names.lock().unwrap()
    }

    /// How often somebody asked for a name.
    pub fn looks(&self) -> usize {
        self.looks.load(Ordering::Relaxed)
    }

    fn dialed(&self) -> Vec<String> {
        let dialed = self.dialed.lock().unwrap();
        dialed.iter().map(ToString::to_string).collect()
    }
}

struct Made(Arc<World>);

impl fmt::Debug for Made {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Made")
    }
}

impl Resolver for Made {
    fn resolve(
        &self,
        address: &Uri,
        config: &Config,
        timeout: NextTimeout,
    ) -> Result<ResolvedSocketAddrs, Error> {
        self.0.looks.fetch_add(1, Ordering::Relaxed);
        let host = address.host().unwrap();
        if host.parse::<Ipv4Addr>().is_ok() {
            return DefaultResolver::default().resolve(address, config, timeout);
        }
        let mut names = self.0.names.lock().unwrap();
        let looks = names.get_mut(host).ok_or(Error::HostNotFound)?;
        let found = if looks.len() > 1 {
            looks.remove(0)
        } else {
            looks[0].clone()
        };
        let mut all = self.empty();
        found.into_iter().for_each(|one| all.push(one));
        Ok(all)
    }
}

impl Connector for Made {
    type Out = Connection;

    fn connect(
        &self,
        details: &ConnectionDetails,
        chained: Option<()>,
    ) -> Result<Option<Connection>, Error> {
        let first = details.addrs[0];
        self.0.dialed.lock().unwrap().push(first);
        let mut addrs = self.empty();
        addrs.push(self.0.servers[&first]);
        let details = ConnectionDetails {
            uri: details.uri,
            addrs,
            config: details.config,
            request_level: details.request_level,
            resolver: details.resolver,
            now: details.now,
            timeout: details.timeout,
            current_time: details.current_time.clone(),
            run_connector: details.run_connector.clone(),
        };
        TcpConnector::default().connect(&details, chained)
    }
}

/// Three names, each at home where it belongs, and the servers behind them.
fn world(api: &Server, news: &Server, lamp: &Server) -> Arc<World> {
    let world = World::default()
        .name("api.example.com", &[&[API]])
        .name("news.example.com", &[&[NEWS]])
        .name("lamp.local", &[&["[fe80::1]:80", LAMP]])
        .server(API, api)
        .server(NEWS, news)
        .server(LAMP, lamp);
    Arc::new(world)
}

fn reach(places: &[&str], has_home: bool) -> Reach {
    let mut uses: Vec<_> = places
        .iter()
        .map(|place| Use::Network((*place).to_owned()))
        .collect();
    uses.push(Use::Microphone);
    uses.extend(has_home.then_some(Use::Home));
    Reach::of(&uses)
}

fn api() -> Reach {
    reach(&["api.example.com"], false)
}

fn get(address: &str) -> Load {
    Load {
        address: address.to_owned(),
        sends: None,
    }
}

fn load(network: &Network, load: &Load, reach: &Reach) -> Result<Answer, Why> {
    network.load(load, reach, Arc::default(), || true)
}

fn answer(status: u16, text: &str) -> Result<Answer, Why> {
    let text = text.to_owned();
    Ok(Answer { status, text })
}

#[test]
fn only_what_somebody_said_yes_to_can_be_reached() {
    let (both, home) = (reach(&["api.example.com"], true), reach(&[], true));
    let way = |reach: &Reach, address: &str| reach.way_to(&Url::parse(address).unwrap());
    for address in [
        "https://api.example.com",
        "https://api.example.com:443/a?b#c",
        "HTTPS://API.example.com/",
    ] {
        assert_eq!(way(&api(), address), Some(Way::Internet), "{address}");
        assert_eq!(way(&both, address), Some(Way::Internet), "{address}");
        assert_eq!(way(&home, address), None, "{address}");
    }
    for address in [
        "http://api.example.com/",
        "https://api.example.com:8443/",
        "https://api.example.com./",
        "https://example.com/",
        "https://a.api.example.com/",
        "https://api.example.com.evil.com/",
        "https://api.example.com@evil.com/",
        "https://me@api.example.com/",
        "https://:word@api.example.com/",
        "https://93.184.215.14/",
        "wss://api.example.com/",
        "file:///etc/passwd",
        "data:text/plain,a",
    ] {
        assert_eq!(way(&api(), address), None, "{address}");
    }
    for address in [
        "http://192.168.7.20/",
        "https://192.168.7.20:8443/",
        "http://lamp.local:8080/",
        "http://lamp.lan/",
        "http://lamp.home.arpa/",
    ] {
        assert_eq!(way(&home, address), Some(Way::Home), "{address}");
        assert_eq!(way(&api(), address), None, "{address}");
    }
    for address in [
        "http://localhost/",
        "http://lamp/",
        "http://local/",
        "http://what-nok-sings.evil.com/",
        "http://[fe80::1]/",
        "http://me@lamp.local/",
        "ftp://lamp.local/",
    ] {
        assert_eq!(way(&both, address), None, "{address}");
    }
    assert_eq!(way(&Reach::default(), "http://lamp.local/"), None);
}

#[test]
fn one_reach_covers_another_with_all_its_places() {
    let (none, home) = (Reach::default(), reach(&[], true));
    let (one, two) = (
        api(),
        reach(&["news.example.com", "api.example.com"], false),
    );
    for (larger, smaller) in [(&home, &none), (&one, &none), (&two, &one)] {
        assert!(larger.covers(smaller) && larger.covers(larger));
        assert!(!smaller.covers(larger));
    }
    assert!(!home.covers(&one) && !one.covers(&home));
}

#[test]
fn a_place_gives_an_answer_and_takes_something() {
    let server = Server::with(true, &[ok("ฝนตก")]);
    let lamp = Server::with(
        false,
        &["HTTP/1.1 404 No\r\nContent-Length: 2\r\n\r\nno".into()],
    );
    let world = world(&server, &server, &lamp);
    let network = world.network();
    let asked = get("https://api.example.com/now?in=BKK");
    assert_eq!(load(&network, &asked, &api()), answer(200, "ฝนตก"));
    assert_eq!(server.lines(), ["get /now?in=bkk http/1.1"]);
    for (method, line) in [
        (Method::Post, "post /on http/1.1"),
        (Method::Put, "put /on http/1.1"),
    ] {
        let sends = Some((method, "{\"bri\":9}".to_owned()));
        let address = "http://lamp.local/on".to_owned();
        let asked = Load { address, sends };
        assert_eq!(load(&network, &asked, &reach(&[], true)), answer(404, "no"));
        let heard = lamp.heard.lock().unwrap().pop().unwrap();
        assert_eq!((&*heard.first_line, &*heard.body), (line, "{\"bri\":9}"));
    }
    assert_eq!(world.dialed(), [API, LAMP, LAMP]);
}

#[test]
fn a_server_leads_only_to_where_the_plugin_may_go() {
    let news = Server::with(true, &[ok("news")]);
    let lamp = Server::with(false, &[ok("lamp")]);
    let (one, all) = (api(), reach(&["api.example.com", "news.example.com"], true));
    for (to, reach, expected) in [
        ("https://news.example.com/b", &all, answer(200, "news")),
        ("https://news.example.com/b", &one, Err(Why::Place)),
        ("http://news.example.com/b", &all, Err(Why::Place)),
        ("https://news.example.com:444/b", &all, Err(Why::Place)),
        ("//evil.com/b", &all, Err(Why::Place)),
        // Each may be asked, but not because a server on the internet wants it.
        ("http://lamp.local/", &all, Err(Why::Place)),
        ("http://192.168.7.20/", &all, Err(Why::Place)),
        ("https://[", &all, Err(Why::Failed)),
    ] {
        let first = Server::with(true, &[sent_on(302, to)]);
        let world = world(&first, &news, &lamp);
        let asked = get("https://api.example.com/a");
        assert_eq!(load(&world.network(), &asked, reach), expected, "{to}");
        assert_eq!(first.lines().len(), 1);
        assert_eq!(world.dialed().len(), 1 + usize::from(expected.is_ok()));
    }
    assert_eq!((news.lines().len(), lamp.lines().len()), (1, 0));
    // And a device does not lead out of the home.
    let lamp = Server::with(false, &[sent_on(302, "https://api.example.com/")]);
    let world = world(&news, &news, &lamp);
    let asked = get("http://lamp.local/");
    assert_eq!(load(&world.network(), &asked, &all), Err(Why::Place));
}

#[test]
fn what_was_sent_goes_along_only_when_the_server_wants_the_same_again() {
    for (status, line, body) in [
        (301, "get /b http/1.1", ""),
        (303, "get /b http/1.1", ""),
        (307, "post /b http/1.1", "{}"),
        (308, "post /b http/1.1", "{}"),
    ] {
        let server = Server::with(true, &[sent_on(status, "b"), ok("")]);
        let world = world(&server, &server, &server);
        let address = "https://api.example.com/a".to_owned();
        let sends = Some((Method::Post, "{}".to_owned()));
        let asked = Load { address, sends };
        assert_eq!(load(&world.network(), &asked, &api()), answer(200, ""));
        let heard = server.heard.lock().unwrap().pop().unwrap();
        assert_eq!((&*heard.first_line, &*heard.body), (line, body));
    }
}

#[test]
fn a_request_is_sent_on_three_times_and_each_time_counts() {
    let on = sent_on(302, "/again");
    let asked = get("https://api.example.com/");
    let run = |answers: &[String], most: usize| {
        let server = Server::with(true, answers);
        let world = world(&server, &server, &server);
        let mut count = 0;
        let may_go_on = || {
            count += 1;
            count <= most
        };
        let network = world.network();
        let loaded = network.load(&asked, &api(), Arc::default(), may_go_on);
        (loaded, server.lines().len())
    };
    let three = [on.clone(), on.clone(), on.clone(), ok("there")];
    assert_eq!(run(&three, 9), (answer(200, "there"), 4));
    // What does not go out any more does not count.
    assert_eq!(run(&[on], 3), (Err(Why::Failed), 4));
    assert_eq!(run(&three, 1), (Err(Why::Many), 2));
    // Without an address there is nothing to go on to, and another status is an answer.
    let lost = "HTTP/1.1 302 Away\r\nContent-Length: 0\r\n\r\n".to_owned();
    assert_eq!(run(&[lost], 9).0, Err(Why::Failed));
    let same = "HTTP/1.1 304 Same\r\nLocation: /b\r\n\r\n".to_owned();
    assert_eq!(run(&[same], 9), (answer(304, ""), 1));
}

#[test]
fn a_name_that_leads_home_is_refused_before_anything_goes_out() {
    let server = Server::with(true, &[ok("")]);
    for found in [
        &["192.168.7.20:443"][..],
        &["127.0.0.1:443"],
        &["[::1]:443"],
        &["169.254.169.254:443"],
        // One of them is enough.
        &[API, "192.168.7.20:443"],
    ] {
        let world = World::default().name("api.example.com", &[found]);
        let world = Arc::new(world.server(API, &server));
        let asked = get("https://api.example.com/");
        let all = reach(&["api.example.com"], true);
        assert_eq!(load(&world.network(), &asked, &all), Err(Why::Place));
        assert!(world.dialed().is_empty(), "{found:?}");
    }
    // At home, this computer is refused, and what is elsewhere too.
    let home = reach(&[], true);
    for address in [
        "http://127.0.0.1/",
        "http://0.0.0.0/",
        "http://192.168.7.5/",
        "http://192.168.8.1/",
        "http://2130706433/",
        "http://93.184.215.14/",
        "http://lamp.local/",
    ] {
        let world = Arc::new(World::default().name("lamp.local", &[&[LAMP, API]]));
        assert_eq!(
            load(&world.network(), &get(address), &home),
            Err(Why::Place)
        );
        assert!(world.dialed().is_empty(), "{address}");
    }
    let world = Arc::new(World::default().name("lamp.local", &[&["[fe80::1]:80"]]));
    let asked = get("http://lamp.local/");
    assert_eq!(load(&world.network(), &asked, &home), Err(Why::Failed));
    // Nobody knows where anything leads.
    let network = Network {
        look_nearby: Arc::new(|| Err(io::ErrorKind::Other.into())),
        ..world.network()
    };
    assert_eq!(load(&network, &asked, &home), Err(Why::Failed));
    assert!(world.dialed().is_empty());
}

#[test]
fn a_name_that_changes_its_address_leads_to_the_one_that_was_checked() {
    let server = Server::with(true, &[sent_on(302, "/again"), ok("")]);
    let looks: [&[&str]; 2] = [&[API], &["192.168.7.20:443"]];
    let world = World::default().name("api.example.com", &looks);
    let world = Arc::new(world.server(API, &server));
    // The name has the other address as soon as it was looked up, and the connection still goes to the first one. The second
    // request looks again.
    let asked = get("https://api.example.com/");
    assert_eq!(load(&world.network(), &asked, &api()), Err(Why::Place));
    assert_eq!(world.looks(), 2);
    assert_eq!(world.dialed(), [API]);
    assert_eq!(server.lines().len(), 1);
}

#[test]
fn a_wrong_certificate_gets_nothing() {
    let server = Server::with(true, &[ok("")]);
    let asked = |name: &str| get(&format!("https://{name}/?singer=nok"));
    let world = World::default()
        .name("api.example.com", &[&[API]])
        .name("other.example.com", &[&[API]])
        .server(API, &server);
    let network = Arc::new(world).network();
    let other = reach(&["other.example.com"], false);
    // It is for other names.
    assert_eq!(
        load(&network, &asked("other.example.com"), &other),
        Err(Why::Failed)
    );
    // Nobody vouches for it.
    let strict = Network {
        roots: RootCerts::WebPki,
        ..network.clone()
    };
    assert_eq!(
        load(&strict, &asked("api.example.com"), &api()),
        Err(Why::Failed)
    );
    assert!(server.lines().is_empty());
    assert!(load(&network, &asked("api.example.com"), &api()).is_ok());
}

#[test]
fn an_answer_has_up_to_1_mb_of_text() {
    let most = MOST_LOADED as usize;
    for (length, fits) in [(most, true), (most + 1, false)] {
        // With its length, and without.
        let text = "a".repeat(length);
        for answers in [ok(&text), format!("HTTP/1.0 200 OK\r\n\r\n{text}")] {
            let talk = move |stream: &mut dyn Stream, _: &str| {
                let _ = stream.write_all(answers.as_bytes());
            };
            let server = Server::talks(false, Box::new(talk));
            let world = Arc::new(World::default().server(LAMP, &server));
            let asked = get("http://192.168.7.20/");
            let loaded = load(&world.network(), &asked, &reach(&[], true));
            assert_eq!(loaded.map(|it| it.text.len()).ok(), fits.then_some(length));
        }
    }
    let picture = |stream: &mut dyn Stream, _: &str| {
        let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n\xff\xd8");
    };
    let server = Server::talks(false, Box::new(picture));
    let world = Arc::new(World::default().server(LAMP, &server));
    let asked = get("http://192.168.7.20/");
    let loaded = load(&world.network(), &asked, &reach(&[], true));
    assert_eq!(loaded, Err(Why::Failed));
}

/// Sends a byte now and then, for as long as somebody listens.
fn drips(stream: &mut dyn Write) {
    while stream.write_all(b"a").and_then(|()| stream.flush()).is_ok() {
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn an_answer_without_an_end_is_over_in_time() {
    let silent = |_: &mut dyn Stream, _: &str| thread::sleep(Duration::from_secs(5));
    let in_head = |stream: &mut dyn Stream, _: &str| {
        let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nX: ");
        drips(stream);
    };
    let in_body = |stream: &mut dyn Stream, _: &str| {
        let _ = stream.write_all(b"HTTP/1.1 200 OK\r\n\r\n");
        drips(stream);
    };
    // Nobody reads what comes with this one.
    let on_the_way = |stream: &mut dyn Stream, _: &str| {
        let _ = stream.write_all(b"HTTP/1.1 302 Away\r\nLocation: /\r\n\r\n");
        drips(stream);
    };
    let talks: [Talk; 4] = [
        Box::new(silent),
        Box::new(in_head),
        Box::new(in_body),
        Box::new(on_the_way),
    ];
    for talk in talks {
        in_time(&Server::talks(false, talk), "http://192.168.7.20/");
    }
    // And one that never gets as far as an answer, because the encryption does not begin.
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let at = listener.local_addr().unwrap();
    thread::spawn(move || {
        let (mut stream, _): (TcpStream, _) = listener.accept().unwrap();
        // The head of a message that is as long as one can be.
        let _ = stream.write_all(&[0x16, 3, 3, 0x40, 0]);
        drips(&mut stream);
    });
    let heard = Arc::default();
    in_time(&Server { at, heard }, "https://192.168.7.20:80/");
}

#[track_caller]
fn in_time(server: &Server, address: &str) {
    let world = Arc::new(World::default().server(LAMP, server));
    let network = Network {
        patience: Duration::from_millis(300),
        ..world.network()
    };
    let start = Instant::now();
    let loaded = load(&network, &get(address), &reach(&[], true));
    assert_eq!(loaded, Err(Why::Failed));
    let took = start.elapsed();
    assert!(took < Duration::from_secs(3), "{took:?}");
}

#[test]
fn nothing_goes_out_once_it_is_over() {
    let server = Server::with(false, &[ok("")]);
    let world = Arc::new(World::default().server(LAMP, &server));
    let asked = get("http://192.168.7.20/");
    let home = reach(&[], true);
    let over = Arc::new(AtomicBool::new(true));
    let loaded = world.network().load(&asked, &home, over, || true);
    assert_eq!(loaded, Err(Why::Failed));
    assert_eq!(world.looks(), 0);
    // It is over while the connection is made.
    let is_over = Arc::new(AtomicBool::new(false));
    let network = Network {
        connect: Arc::new(Ends(Made(world.clone()), is_over.clone())),
        ..world.network()
    };
    let loaded = network.load(&asked, &home, is_over, || true);
    assert_eq!(loaded, Err(Why::Failed));
    assert_eq!(world.dialed(), [LAMP]);
    // And while the name is looked up.
    let is_over = Arc::new(AtomicBool::new(false));
    let network = Network {
        look_nearby: Arc::new({
            let is_over = is_over.clone();
            move || {
                is_over.store(true, Ordering::Relaxed);
                Ok(Nearby::alone_at(Ipv4Addr::new(192, 168, 7, 5)))
            }
        }),
        ..world.network()
    };
    let loaded = network.load(&asked, &home, is_over, || true);
    assert_eq!(loaded, Err(Why::Failed));
    assert_eq!(world.dialed(), [LAMP]);
    assert!(server.lines().is_empty());
}

/// Ends the trip as soon as it has a connection.
#[derive(Debug)]
struct Ends(Made, Arc<AtomicBool>);

impl Connector for Ends {
    type Out = Connection;

    fn connect(
        &self,
        details: &ConnectionDetails,
        chained: Option<()>,
    ) -> Result<Option<Connection>, Error> {
        let connection = self.0.connect(details, chained);
        self.1.store(true, Ordering::Relaxed);
        connection
    }
}

/// The one that people get, without asking anybody.
#[test]
fn the_real_network_is_as_the_page_says() {
    let network = Network::default();
    assert_eq!(network.patience, Duration::from_secs(10));
    assert!(matches!(network.roots, RootCerts::WebPki));
    for (address, reach) in [
        ("http://127.0.0.1/", reach(&[], true)),
        ("https://evil.com/", api()),
    ] {
        assert!(load(&network, &get(address), &reach).is_err());
    }
}

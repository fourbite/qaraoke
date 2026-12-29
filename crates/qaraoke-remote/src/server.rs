//! The server: a port, and a thread for each connection.

use std::{
    fmt::{self, Display, Formatter},
    io,
    net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpListener, TcpStream},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use crate::{
    ask::{Ask, Open, lock},
    code::Code,
    connections::{Connection, Connections, Timed},
    door::{Door, Visit},
    guests::{Guest, Guests},
    home::Home,
    http::{Refusal, Request, Response},
    visitors::Visitors,
    wish::{Key, Wish},
};

/// The same one each time when it is free, because a phone keeps the name of its guest for one address and
/// port.
const PORT: u16 = 5272;

/// The time between two looks for a new connection. Waiting for one without an end could not be stopped when
/// the network is gone.
const LOOK_PAUSE: Duration = Duration::from_millis(25);

/// The time that a phone has to send its request, and again to take the answer.
const PATIENCE: Duration = Duration::from_secs(5);

/// The time that the app has for an answer. It is short of time while it reads a large library.
const APP_PATIENCE: Duration = Duration::from_secs(3);

/// Why phones cannot be let in.
#[derive(Debug)]
pub enum StartError {
    /// This computer is in no network, or only in one that is no home network, such as a VPN.
    NoHomeNetwork,
    /// It is in one, but nothing says that this is the one at home. It may be a VPN that looks like a cable.
    UnknownNetwork,
    System(io::Error),
}

impl Display for StartError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoHomeNetwork => f.write_str("this computer is in no home network"),
            Self::UnknownNetwork => f.write_str("no network is known to be the one at home"),
            Self::System(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for StartError {}

impl From<io::Error> for StartError {
    fn from(error: io::Error) -> Self {
        Self::System(error)
    }
}

/// Phones on the home network can ask for songs as long as this is there. Dropping it closes the port
/// and forgets the code and whose songs are whose. The songs stay in the queue.
pub struct Remote {
    home: Home,
    address: SocketAddrV4,
    round: Arc<Mutex<Arc<Round>>>,
    is_over: Arc<AtomicBool>,
    listener: Option<JoinHandle<()>>,
}

/// Everything that belongs to one code.
struct Round {
    code: Code,
    door: Door,
    open: Open,
    visitors: Mutex<Visitors>,
}

impl Round {
    fn new(address: SocketAddrV4) -> io::Result<Arc<Self>> {
        let code = Code::new().map_err(|error| io::Error::other(error.to_string()))?;
        Ok(Arc::new(Self {
            code,
            door: Door::new(address, code),
            open: Arc::new(Mutex::new(Some(Guests::default()))),
            visitors: Mutex::new(Visitors::new(Instant::now())),
        }))
    }

    /// From here on, no request changes anything, also one that waits for the app already.
    fn end(&self) {
        *lock(&self.open) = None;
    }
}

impl Remote {
    /// Lets phones in, with a new code. `ask` is called from other threads and must not wait: it hands the
    /// [`Ask`] to the thread that has the party.
    // untested: depends on the network of the computer that runs the test. The example `party` does it
    pub fn start(ask: impl Fn(Ask) + Send + Sync + 'static) -> Result<Self, StartError> {
        Self::start_in(Home::find()?, PORT, ask)
    }

    /// Lets only this computer in, to try the page without a network.
    pub fn start_alone(ask: impl Fn(Ask) + Send + Sync + 'static) -> Result<Self, StartError> {
        Self::start_in(Home::ALONE, 0, ask)
    }

    pub(crate) fn start_in(
        home: Home,
        port: u16,
        ask: impl Fn(Ask) + Send + Sync + 'static,
    ) -> Result<Self, StartError> {
        Self::start_on(listen(home.address, port)?, home, PATIENCE, ask)
    }

    pub(crate) fn start_on(
        listener: TcpListener,
        home: Home,
        patience: Duration,
        ask: impl Fn(Ask) + Send + Sync + 'static,
    ) -> Result<Self, StartError> {
        listener.set_nonblocking(true)?;
        let address = SocketAddrV4::new(home.address, listener.local_addr()?.port());
        let round = Arc::new(Mutex::new(Round::new(address)?));
        let is_over = Arc::new(AtomicBool::new(false));
        let server = Arc::new(Server {
            home,
            round: round.clone(),
            patience,
            ask: Box::new(ask),
        });
        let thread = thread::Builder::new().name("remote".to_owned());
        let run = {
            let is_over = is_over.clone();
            move || server.listen(&listener, &is_over)
        };
        let listener = thread.spawn(run)?;
        Ok(Self {
            home,
            address,
            round,
            is_over,
            listener: Some(listener),
        })
    }

    /// What a phone opens. The code is the last part.
    pub fn address(&self) -> String {
        format!("http://{}/{}/", self.address, lock(&self.round).code)
    }

    /// The network that the phones are in. It can go while the server is on, and nothing in here looks after
    /// that.
    pub fn home(&self) -> Home {
        self.home
    }

    /// How many phones asked something in the last two minutes.
    pub fn phones(&self) -> usize {
        let round = lock(&self.round).clone();
        lock(&round.visitors).count(Instant::now())
    }

    /// Sends all phones away at once, and makes a new code for the ones that may come back. The port stays,
    /// because a phone keeps the name of its guest for it. Without a new code, nobody can come back.
    pub fn change_code(&self) -> io::Result<()> {
        let mut round = lock(&self.round);
        round.end();
        *round = Round::new(self.address)?;
        Ok(())
    }

    /// Sends all phones away at once, without waiting for anything. The port closes a moment later, and dropping
    /// this waits for it.
    pub fn close(&self) {
        lock(&self.round).end();
        self.is_over.store(true, Ordering::Relaxed);
    }
}

impl Drop for Remote {
    fn drop(&mut self) {
        self.close();
        // It never waits for a phone or for the app.
        let _ = self.listener.take().map(JoinHandle::join);
    }
}

/// Listens at this port, or at any other one when another program has it.
pub(crate) fn listen(address: Ipv4Addr, port: u16) -> io::Result<TcpListener> {
    TcpListener::bind((address, port)).or_else(|_| TcpListener::bind((address, 0)))
}

struct Server {
    home: Home,
    /// Each request belongs to the one that it began with.
    round: Arc<Mutex<Arc<Round>>>,
    patience: Duration,
    ask: Box<dyn Fn(Ask) + Send + Sync>,
}

impl Server {
    fn listen(self: &Arc<Self>, listener: &TcpListener, is_over: &AtomicBool) {
        let connections = Connections::default();
        while !is_over.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((stream, SocketAddr::V4(from))) if self.home.has(*from.ip()) => {
                    if let Some(connection) = connections.open(*from.ip()) {
                        self.talk(stream, *from.ip(), connection);
                    }
                }
                // Nobody outside the home network gets a single byte.
                Ok(_) => {}
                // Nobody is there, or the system has no room for another connection just now.
                Err(_) => thread::sleep(LOOK_PAUSE),
            }
        }
    }

    fn talk(self: &Arc<Self>, stream: TcpStream, address: Ipv4Addr, connection: Connection) {
        let server = self.clone();
        let thread = thread::Builder::new().name("remote phone".to_owned());
        // Without room for a thread, the connection just closes.
        let _ = thread.spawn(move || {
            // The phone is told nothing when it is gone or too slow.
            let _ = server.answer(stream, address);
            drop(connection);
        });
    }

    fn answer(&self, stream: TcpStream, address: Ipv4Addr) -> io::Result<()> {
        // On some systems it is like the listener, which does not wait.
        stream.set_nonblocking(false)?;
        let mut stream = Timed::new(stream, self.patience);
        let request = Request::read(&mut stream);
        let response = request.ok_or(Refusal::NotFound);
        let response = response.and_then(|request| self.respond(&request, address));
        stream.renew(self.patience);
        let response = response.unwrap_or_else(Response::from);
        response.write(&mut stream)
    }

    /// Everybody without the code gets the same answer, and uses up nothing of what is for the guests.
    fn respond(&self, request: &Request, address: Ipv4Addr) -> Result<Response, Refusal> {
        let round = lock(&self.round).clone();
        let rest = match round.door.let_in(request).ok_or(Refusal::NotFound)? {
            // It costs the app nothing, and it can say why nothing else works.
            Visit::Page => return Ok(Response::page()),
            Visit::Party(rest) => rest,
        };
        let wish = Wish::read(request, rest);
        let cost = wish.as_ref().map_or(1, Wish::cost);
        lock(&round.visitors).ask(address, cost, Instant::now())?;
        let key = Key::read(request)?;
        let (ask, answer) = Ask::new(wish?, Guest { key, address }, round.open.clone());
        (self.ask)(ask);
        let response = answer.response.recv_timeout(APP_PATIENCE);
        response.map_err(|_| Refusal::Busy)
    }
}

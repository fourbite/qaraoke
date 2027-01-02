//! The server for programs on this computer. Each is the other end of a script, over a WebSocket. docs/remote.md says who could do
//! harm with it and what stops them.

use std::{
    fmt::{self, Display, Formatter},
    io::{self, BufReader, Write},
    net::{Ipv4Addr, Shutdown, TcpListener, TcpStream},
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

use qaraoke_plugins::script::Outside;

use crate::{
    ask::lock,
    connections::{Connection, Connections, Timed},
    home::Home,
    http::{Refusal, Request, Response},
    listener::Listener,
    websocket::{self, End, Heard, Reader},
};

/// What a program says it speaks, next to its code.
const PROTOCOL: &str = "qaraoke.v1";

/// The time that a program has to say what it wants, and again to take the answer.
const PATIENCE: Duration = Duration::from_secs(5);

/// After each frame of a program, so that one that sends without an end keeps nothing busy.
const PAUSE: Duration = Duration::from_millis(20);

/// For a program that broke the rules of ours and not of WebSocket.
const REFUSED: u16 = 1008;
/// For one that ends the connection itself.
const GOODBYE: u16 = 1000;

/// The code that lets a program in. Nobody types it, so it is as long as it has to be: nobody guesses 128 bits.
/// Two of them are compared as one number, which takes the same time wherever they differ.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ProgramCode(u128);

impl ProgramCode {
    pub fn new() -> io::Result<Self> {
        let mut bytes = [0; 16];
        getrandom::fill(&mut bytes).map_err(|error| io::Error::other(error.to_string()))?;
        Ok(Self(u128::from_ne_bytes(bytes)))
    }

    /// One that was written down before.
    pub fn read(text: &str) -> Option<Self> {
        let is_whole = text.len() == 32 && text.bytes().all(|byte| byte.is_ascii_hexdigit());
        let code = u128::from_str_radix(text, 16).ok();
        code.filter(|_| is_whole).map(Self)
    }
}

impl Display for ProgramCode {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{:032x}", self.0)
    }
}

/// Programs on this computer can come in as long as this is there. Dropping it closes the port. Those that are in stay until the
/// app lets go of them.
pub struct Programs {
    door: Arc<Door>,
    listener: Listener,
}

struct Door {
    /// None after the end.
    code: Mutex<Option<ProgramCode>>,
    open: Box<dyn Fn() -> Outside + Send + Sync>,
    inside: Connections,
    patience: Duration,
}

impl Programs {
    /// Always the same, because it is written into each program. So there is none when another program has it.
    pub const PORT: u16 = 5273;

    /// Lets in who has this code. `open` is called on another thread for each of them. It gives one end to the app, and
    /// must not wait. With port 0, the system chooses one, for tests.
    pub fn start(
        port: u16,
        code: ProgramCode,
        open: impl Fn() -> Outside + Send + Sync + 'static,
    ) -> io::Result<Self> {
        Self::start_with(port, code, PATIENCE, open)
    }

    pub(crate) fn start_with(
        port: u16,
        code: ProgramCode,
        patience: Duration,
        open: impl Fn() -> Outside + Send + Sync + 'static,
    ) -> io::Result<Self> {
        let door = Arc::new(Door {
            code: Mutex::new(Some(code)),
            open: Box::new(open),
            inside: Connections::default(),
            patience,
        });
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
        let listener = {
            let door = door.clone();
            Listener::start(listener, Home::ALONE, move |stream, connection| {
                // The program is told nothing when it is gone or too slow.
                let _ = door.answer(stream, connection);
            })?
        };
        Ok(Self { door, listener })
    }

    /// What a program opens. The code is not in it, because addresses are written down in many places.
    pub fn address(&self) -> String {
        format!("ws://{}", self.listener.address)
    }

    /// From here on, `open` is only called for somebody with this code. Those that came with the one before are all with the app
    /// by now, which has to let go of them.
    pub fn change_code(&self, code: ProgramCode) {
        *lock(&self.door.code) = Some(code);
    }

    /// Lets nobody in any more, without waiting for anything. The port closes a moment later, and dropping this waits for it.
    pub fn close(&self) {
        *lock(&self.door.code) = None;
        self.listener.close();
    }
}

impl Drop for Programs {
    fn drop(&mut self) {
        self.close();
    }
}

/// A program that may come in.
struct Guest {
    outside: Outside,
    /// The answer to its greeting.
    accept: String,
    inside: Connection,
}

impl Door {
    fn answer(&self, stream: TcpStream, connection: Connection) -> io::Result<()> {
        // On some systems it is like the listener, which does not wait.
        stream.set_nonblocking(false)?;
        let mut timed = Timed::new(stream.try_clone()?, self.patience);
        let request = Request::read(&mut timed).ok_or(Refusal::NotFound);
        let guest = request.and_then(|request| self.let_in(&request, connection.address));
        timed.renew(self.patience);
        let guest = match guest {
            Ok(guest) => guest,
            Err(refusal) => return Response::from(refusal).write(&mut timed),
        };
        // The places for those without the code are not for the ones inside.
        drop(connection);
        write!(
            timed,
            "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
             Sec-WebSocket-Accept: {}\r\nSec-WebSocket-Protocol: {PROTOCOL}\r\n\r\n",
            guest.accept
        )?;
        stream.set_read_timeout(None)?;
        stream.set_write_timeout(None)?;
        // A beat is late when the system waits for more to send along.
        stream.set_nodelay(true)?;
        talk(stream, guest.outside)?;
        drop(guest.inside);
        Ok(())
    }

    /// Whatever is wrong, it is the same refusal, so that nobody without the code learns anything.
    fn let_in(&self, request: &Request, address: Ipv4Addr) -> Result<Guest, Refusal> {
        let greeting = Greeting::read(request).ok_or(Refusal::NotFound)?;
        // It stays locked until the app has its end, so that nobody comes in with a code that is not good any more.
        let code = lock(&self.code);
        if !code.is_some_and(|code| greeting.codes.contains(&code)) {
            return Err(Refusal::NotFound);
        }
        let inside = self.inside.open(address).ok_or(Refusal::Busy)?;
        Ok(Guest {
            outside: (self.open)(),
            accept: websocket::accept(greeting.key),
            inside,
        })
    }
}

/// What a program sends first, when it is one that can come in.
struct Greeting<'a> {
    key: &'a str,
    codes: Vec<ProgramCode>,
}

impl<'a> Greeting<'a> {
    fn read(request: &'a Request) -> Option<Self> {
        let is_plain = request.method == "GET" && request.target == "/";
        let upgrades = |name: &str, to: &str| {
            let mut all = words(request, name);
            all.any(|word| word.eq_ignore_ascii_case(to))
        };
        let is_greeting = is_plain
            && upgrades("connection", "upgrade")
            && upgrades("upgrade", "websocket")
            && request.only("sec-websocket-version") == Some("13");
        let speaks = || words(request, "sec-websocket-protocol");
        if !is_greeting || !speaks().any(|it| it == PROTOCOL) {
            return None;
        }
        Some(Self {
            key: request.only("sec-websocket-key")?,
            codes: speaks().filter_map(ProgramCode::read).collect(),
        })
    }
}

/// The values of a header that is a list.
fn words<'a>(request: &'a Request, name: &str) -> impl Iterator<Item = &'a str> {
    let values: Vec<_> = request.all(name).collect();
    values
        .into_iter()
        .flat_map(|all| all.split(','))
        .map(str::trim)
}

/// Goes on until one of the two is gone.
fn talk(stream: TcpStream, outside: Outside) -> io::Result<()> {
    let outside = Arc::new(outside);
    let of_end = stream.try_clone()?;
    // Both threads may be waiting for the program, and this wakes them.
    outside.when_over(move || _ = of_end.shutdown(Shutdown::Both));
    let to = Arc::new(Mutex::new(stream.try_clone()?));
    let tells = {
        let (outside, to) = (outside.clone(), to.clone());
        move || {
            while let Some(text) = outside.next()
                && websocket::write_text(&mut *lock(&to), &text).is_ok()
            {}
            outside.leave();
        }
    };
    let thread = thread::Builder::new().name("remote program".to_owned());
    if thread.spawn(tells).is_err() {
        // untested: only a computer without room for a thread gets here
        outside.leave();
    }
    if let Err(End::Wrong(number, reason)) = hear(stream, &outside, &to) {
        // It may be gone already.
        let _ = websocket::write_close(&mut *lock(&to), number, &reason);
    }
    outside.leave();
    Ok(())
}

/// Takes in all that the program says, until it ends the connection or says something wrong.
fn hear(stream: TcpStream, outside: &Outside, to: &Mutex<TcpStream>) -> Result<(), End> {
    let mut reader = Reader::new(BufReader::new(stream));
    loop {
        match reader.next()? {
            Heard::Text(text) => {
                let taken = outside.take(&text);
                taken.map_err(|why| End::Wrong(REFUSED, why.into()))?;
            }
            Heard::Ping(content) => websocket::write_pong(&mut *lock(to), &content)?,
            Heard::Nothing => {}
            Heard::Close => return Ok(websocket::write_close(&mut *lock(to), GOODBYE, "")?),
        }
        thread::sleep(PAUSE);
    }
}

//! A port, and a thread for each connection to it. Who may say what is not decided here.

use std::{
    io,
    net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpListener, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

use crate::{
    connections::{Connection, Connections},
    home::Home,
};

/// The time between two looks for a new connection. Waiting for one without an end could not be stopped when
/// the network is gone.
const LOOK_PAUSE: Duration = Duration::from_millis(25);

/// Listens as long as it is there. Dropping it waits until the port is closed, but never for a connection.
pub(crate) struct Listener {
    pub address: SocketAddrV4,
    is_over: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Listener {
    /// `talk` has each connection from this home, on a thread of its own, and lets go of the [`Connection`] when it does not
    /// count any more.
    pub fn start(
        listener: TcpListener,
        home: Home,
        talk: impl Fn(TcpStream, Connection) + Send + Sync + 'static,
    ) -> io::Result<Self> {
        listener.set_nonblocking(true)?;
        let address = SocketAddrV4::new(home.address, listener.local_addr()?.port());
        let is_over = Arc::new(AtomicBool::new(false));
        let run = {
            let (is_over, talk) = (is_over.clone(), Arc::new(talk));
            move || listen(&listener, home, &is_over, &talk)
        };
        let thread = thread::Builder::new().name("remote".to_owned());
        Ok(Self {
            address,
            is_over,
            thread: Some(thread.spawn(run)?),
        })
    }

    /// Takes no more connections. The port closes a moment later.
    pub fn close(&self) {
        self.is_over.store(true, Ordering::Relaxed);
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.close();
        let _ = self.thread.take().map(JoinHandle::join);
    }
}

fn listen(
    listener: &TcpListener,
    home: Home,
    is_over: &AtomicBool,
    talk: &Arc<impl Fn(TcpStream, Connection) + Send + Sync + 'static>,
) {
    let connections = Connections::default();
    while !is_over.load(Ordering::Relaxed) {
        match listener.accept() {
            Ok((stream, SocketAddr::V4(from))) if home.has(*from.ip()) => {
                if let Some(connection) = connections.open(*from.ip()) {
                    let talk = talk.clone();
                    let thread = thread::Builder::new().name("remote talk".to_owned());
                    // Without room for a thread, the connection just closes.
                    let _ = thread.spawn(move || talk(stream, connection));
                }
            }
            // Nobody outside the home network gets a single byte.
            Ok(_) => {}
            // Nobody is there, or the system has no room for another connection just now.
            Err(_) => thread::sleep(LOOK_PAUSE),
        }
    }
}

/// Listens at this port, or at any other one when another program has it.
pub(crate) fn bind(address: Ipv4Addr, port: u16) -> io::Result<TcpListener> {
    TcpListener::bind((address, port)).or_else(|_| TcpListener::bind((address, 0)))
}

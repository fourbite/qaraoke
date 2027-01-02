//! How many connections there are at once, and how long one may take.

use std::{
    collections::HashMap,
    io::{self, ErrorKind, Read, Write},
    net::{Ipv4Addr, TcpStream},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use crate::ask::lock;

/// Each has a thread. A browser opens up to six for one page.
const FROM_ONE: usize = 8;
const FROM_ALL: usize = 128;

/// The open connections of each address.
#[derive(Clone, Default)]
pub(crate) struct Connections(Arc<Mutex<HashMap<Ipv4Addr, usize>>>);

/// Counts for as long as it is there.
pub(crate) struct Connection {
    all: Connections,
    pub address: Ipv4Addr,
}

impl Connections {
    /// `None` when there are too many.
    pub fn open(&self, address: Ipv4Addr) -> Option<Connection> {
        let mut counts = lock(&self.0);
        let has_room = counts.values().sum::<usize>() < FROM_ALL;
        let count = counts.get(&address).copied().unwrap_or_default();
        if !has_room || count >= FROM_ONE {
            return None;
        }
        counts.insert(address, count + 1);
        Some(Connection {
            all: self.clone(),
            address,
        })
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        let mut counts = lock(&self.all.0);
        let count = counts.entry(self.address).or_default();
        *count = count.saturating_sub(1);
        counts.retain(|_, count| *count > 0);
    }
}

/// A connection that ends at a fixed time, however slowly the other side reads or writes.
pub(crate) struct Timed {
    stream: TcpStream,
    until: Instant,
}

impl Timed {
    pub fn new(stream: TcpStream, patience: Duration) -> Self {
        Self {
            stream,
            until: Instant::now() + patience,
        }
    }

    /// Starts the time again.
    pub fn renew(&mut self, patience: Duration) {
        self.until = Instant::now() + patience;
    }

    fn left(&self) -> io::Result<Option<Duration>> {
        let left = self.until.saturating_duration_since(Instant::now());
        // The system takes no time at all for no limit.
        if left.is_zero() {
            return Err(ErrorKind::TimedOut.into());
        }
        Ok(Some(left))
    }
}

impl Read for Timed {
    fn read(&mut self, to: &mut [u8]) -> io::Result<usize> {
        self.stream.set_read_timeout(self.left()?)?;
        self.stream.read(to)
    }
}

impl Write for Timed {
    fn write(&mut self, from: &[u8]) -> io::Result<usize> {
        self.stream.set_write_timeout(self.left()?)?;
        self.stream.write(from)
    }

    // untested: a TCP stream keeps nothing back, so nobody can see a difference
    fn flush(&mut self) -> io::Result<()> {
        self.stream.flush()
    }
}

#[cfg(test)]
mod tests {
    use std::net::TcpListener;

    use super::*;

    fn address(number: usize) -> Ipv4Addr {
        Ipv4Addr::new(10, 0, 0, number.try_into().unwrap())
    }

    #[test]
    fn nothing_goes_through_when_the_time_is_over() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let mut other = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        other.write_all(b"ab").unwrap();
        let mut timed = Timed::new(listener.accept().unwrap().0, Duration::ZERO);
        let is_over = |error: io::Error| error.kind() == ErrorKind::TimedOut;
        assert!(timed.read(&mut [0; 2]).is_err_and(is_over));
        assert!(timed.write(b"c").is_err_and(is_over));

        timed.renew(Duration::from_secs(20));
        assert_eq!(timed.read(&mut [0; 2]).unwrap(), 2);
        timed.write_all(b"cd").unwrap();
        timed.flush().unwrap();
        drop(timed);
        let mut text = String::new();
        other.read_to_string(&mut text).unwrap();
        assert_eq!(text, "cd");
    }

    #[test]
    fn connections_have_a_limit() {
        let connections = Connections::default();
        let mut open: Vec<_> = (0..8)
            .map(|_| connections.open(address(1)).unwrap())
            .collect();
        assert!(connections.open(address(1)).is_none());
        open.pop();
        open.push(connections.open(address(1)).unwrap());
        assert!(connections.open(address(1)).is_none());

        for number in 8..FROM_ALL {
            open.push(connections.open(address(1 + number / 8)).unwrap());
        }
        assert!(connections.open(address(200)).is_none());
        open.pop();
        open.push(connections.open(address(200)).unwrap());
        assert!(connections.open(address(201)).is_none());
        drop(open);
        // An address that is gone takes no memory.
        assert!(lock(&connections.0).is_empty());
    }
}

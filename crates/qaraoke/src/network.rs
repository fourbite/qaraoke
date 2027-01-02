//! What a plugin loads from the network and sends there, after a yes. docs/architecture.md, The network of a plugin, says what
//! stops one that wants to go elsewhere.
//!
//! A name is looked up once for each connection. What comes back is checked, and the connection goes to exactly that.

use std::{
    error, fmt, io,
    net::IpAddr,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use qaraoke_plugins::{
    Use,
    script::{Load, Method, Why},
};
use qaraoke_remote::Nearby;
use ureq::{
    Agent, Body, Error,
    config::Config,
    http::{Response, Uri, header::LOCATION},
    tls::{RootCerts, TlsConfig},
    unversioned::{
        resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver},
        transport::{
            Buffers, ConnectionDetails, Connector, NextTimeout, RustlsConnector, TcpConnector,
            Transport, time,
        },
    },
};
use url::{Host, Url};

/// For a request with all that it is sent on to.
const PATIENCE: Duration = Duration::from_secs(10);

/// In bytes.
const MOST_LOADED: u64 = 1024 * 1024;

/// How often a server can send a request on to another address.
const MOST_STEPS: usize = 3;

/// The ends of names that only a home network knows. Any other name would be looked up on the internet, and the name alone can
/// tell somebody there something.
const ENDS_AT_HOME: [&str; 3] = [".local", ".lan", ".home.arpa"];

/// Where somebody lets a plugin go.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reach {
    /// The names of computers on the internet.
    places: Vec<String>,
    /// The devices at home.
    has_home: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    Internet,
    Home,
}

impl Reach {
    /// With these, which somebody said yes to.
    pub fn of<'a>(allowed: impl IntoIterator<Item = &'a Use>) -> Self {
        let mut reach = Self::default();
        for one in allowed {
            match one {
                Use::Network(place) => reach.places.push(place.clone()),
                Use::Home => reach.has_home = true,
                Use::Phones | Use::Microphone => {}
            }
        }
        reach
    }

    /// Whether everything that `other` may reach can be reached with this too.
    pub fn covers(&self, other: &Self) -> bool {
        let has = |place| self.places.contains(place);
        other.places.iter().all(has) && (self.has_home || !other.has_home)
    }

    /// Where this address would lead, when it may be asked.
    fn way_to(&self, address: &Url) -> Option<Way> {
        let has_name_of_somebody = !address.username().is_empty() || address.password().is_some();
        let way = self.way_of(address.host()?);
        way.filter(|way| !has_name_of_somebody && way.takes(address))
    }

    /// The same by the name of the computer alone.
    fn way_of(&self, host: Host<&str>) -> Option<Way> {
        let is_at_home = match host {
            Host::Domain(name) if self.places.iter().any(|place| place == name) => {
                return Some(Way::Internet);
            }
            Host::Domain(name) => ENDS_AT_HOME.iter().any(|end| name.ends_with(end)),
            Host::Ipv4(_) => true,
            Host::Ipv6(_) => false,
        };
        (self.has_home && is_at_home).then_some(Way::Home)
    }
}

impl Way {
    /// Whether the kind and the port of this address are good enough.
    fn takes(self, address: &Url) -> bool {
        match self {
            Self::Internet => address.scheme() == "https" && address.port().is_none(),
            Self::Home => matches!(address.scheme(), "http" | "https"),
        }
    }

    /// Whether the connection may go to this. Nothing when it says nothing: a device often has an address of IPv6 too.
    fn may_lead_to(self, address: IpAddr, nearby: &Nearby) -> Option<bool> {
        match self {
            Self::Internet => Some(nearby.is_on_internet(address)),
            Self::Home if address.is_ipv6() => None,
            Self::Home => Some(nearby.is_device(address)),
        }
    }
}

/// What came back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    pub status: u16,
    pub text: String,
}

/// How a request gets out of the computer. Tests bring their own.
#[derive(Clone)]
pub struct Network {
    look_up: Arc<dyn Resolver>,
    look_nearby: Arc<dyn Fn() -> io::Result<Nearby> + Send + Sync>,
    connect: Arc<dyn Connector<Out = Connection>>,
    roots: RootCerts,
    patience: Duration,
}

type Connection = <TcpConnector as Connector>::Out;

impl Default for Network {
    fn default() -> Self {
        Self {
            look_up: Arc::new(DefaultResolver::default()),
            look_nearby: Arc::new(Nearby::look),
            connect: Arc::new(TcpConnector::default()),
            roots: RootCerts::WebPki,
            patience: PATIENCE,
        }
    }
}

impl Network {
    /// Waits for the answer, so it needs a thread of its own. Nothing goes out any more once `is_over`. Whenever a server sends the
    /// request on, `may_go_on` says whether that is not one too many.
    pub fn load(
        &self,
        load: &Load,
        reach: &Reach,
        is_over: Arc<AtomicBool>,
        mut may_go_on: impl FnMut() -> bool,
    ) -> Result<Answer, Why> {
        let mut address = Url::parse(&load.address).map_err(|_| Why::Place)?;
        let way = reach.way_to(&address).ok_or(Why::Place)?;
        let mut sends = load.sends.as_ref();
        let trip = Trip {
            network: self.clone(),
            way,
            until: Instant::now() + self.patience,
            is_over,
        };
        for steps_left in (0..=MOST_STEPS).rev() {
            let response = trip.ask(&address, sends).map_err(|error| why(&error))?;
            let Some(next) = next_address(&response, &address)? else {
                return read(response);
            };
            // A server on the internet never leads into the home either, also when the plugin may go to both.
            if reach.way_to(&next) != Some(way) {
                return Err(Why::Place);
            }
            if steps_left == 0 {
                break;
            }
            if !may_go_on() {
                return Err(Why::Many);
            }
            // Only these two ask for the same once more.
            sends = sends.filter(|_| matches!(response.status().as_u16(), 307 | 308));
            address = next;
        }
        Err(Why::Failed)
    }
}

/// Where the server sends the request on to, if it does.
fn next_address(response: &Response<Body>, now: &Url) -> Result<Option<Url>, Why> {
    if !matches!(response.status().as_u16(), 301 | 302 | 303 | 307 | 308) {
        return Ok(None);
    }
    let next = response.headers().get(LOCATION);
    let next = next.and_then(|next| now.join(next.to_str().ok()?).ok());
    next.map(Some).ok_or(Why::Failed)
}

fn read(response: Response<Body>) -> Result<Answer, Why> {
    let status = response.status().as_u16();
    let body = response.into_body().into_with_config();
    // The reader calls it too long once it has read as much as this, also when that was the end.
    let bytes = body.limit(MOST_LOADED + 1).read_to_vec();
    let bytes = bytes.map_err(|error| why(&error))?;
    let text = String::from_utf8(bytes).map_err(|_| Why::Failed)?;
    Ok(Answer { status, text })
}

fn why(error: &Error) -> Why {
    match error {
        Error::Other(error) if error.is::<Astray>() => Why::Place,
        _ => Why::Failed,
    }
}

/// The name leads to an address where the plugin has no business.
#[derive(Debug)]
struct Astray;

impl fmt::Display for Astray {
    // untested: nobody reads it, but an error needs a text
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the name leads somewhere else")
    }
}

impl error::Error for Astray {}

/// A request with all that it is sent on to. It looks up names, opens connections, and ends them.
#[derive(Clone)]
struct Trip {
    network: Network,
    way: Way,
    until: Instant,
    is_over: Arc<AtomicBool>,
}

impl fmt::Debug for Trip {
    // untested: only the log of ureq would have it, and nobody turns that on
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Trip").finish_non_exhaustive()
    }
}

impl Trip {
    /// Asks once. What is kept of it, such as a connection, is gone after that.
    fn ask(
        &self,
        address: &Url,
        sends: Option<&(Method, String)>,
    ) -> Result<Response<Body>, Error> {
        let roots = self.network.roots.clone();
        let config = Agent::config_builder()
            .user_agent("Qaraoke")
            // One from the environment would look the name up itself.
            .proxy(None)
            .tls_config(TlsConfig::builder().root_certs(roots).build())
            .max_redirects(0)
            .max_redirects_will_error(false)
            .http_status_as_error(false)
            .max_idle_connections(0)
            .timeout_global(Some(self.time_left()?))
            .build();
        let connector = self.clone().chain(RustlsConnector::default());
        let agent = Agent::with_parts(config, connector, self.clone());
        let address = address.as_str();
        let Some((method, text)) = sends else {
            return agent.get(address).call();
        };
        let request = match method {
            Method::Post => agent.post(address),
            Method::Put => agent.put(address),
        };
        request.content_type("application/json").send(text)
    }

    /// An error when nobody waits for the answer any more.
    fn time_left(&self) -> Result<Duration, Error> {
        let left = self.until.saturating_duration_since(Instant::now());
        if left.is_zero() || self.is_over.load(Ordering::Relaxed) {
            return Err(Error::Timeout(ureq::Timeout::Global));
        }
        Ok(left)
    }

    /// The same for one step. The client gives some of them the time that there was at the start.
    fn limit(&self, NextTimeout { after, reason }: NextTimeout) -> Result<NextTimeout, Error> {
        let after = time::Duration::Exact(self.time_left()?.min(*after));
        Ok(NextTimeout { after, reason })
    }
}

impl Resolver for Trip {
    fn resolve(
        &self,
        address: &Uri,
        config: &Config,
        timeout: NextTimeout,
    ) -> Result<ResolvedSocketAddrs, Error> {
        let timeout = self.limit(timeout)?;
        let found = self.network.look_up.resolve(address, config, timeout)?;
        let nearby = (self.network.look_nearby)()?;
        let mut good = self.empty();
        for one in found.iter() {
            match self.way.may_lead_to(one.ip(), &nearby) {
                Some(true) => good.push(*one),
                Some(false) => return Err(Error::Other(Box::new(Astray))),
                None => {}
            }
        }
        if good.is_empty() {
            return Err(Error::HostNotFound);
        }
        Ok(good)
    }
}

impl Connector for Trip {
    type Out = Watched;

    fn connect(
        &self,
        details: &ConnectionDetails,
        chained: Option<()>,
    ) -> Result<Option<Watched>, Error> {
        self.time_left()?;
        let inner = self.network.connect.connect(details, chained)?;
        Ok(inner.map(|inner| Watched {
            inner,
            trip: self.clone(),
        }))
    }
}

/// A connection on which nothing goes on after the end of its trip. It lies below the encryption, so that holds for that too.
#[derive(Debug)]
struct Watched {
    inner: Connection,
    trip: Trip,
}

impl Transport for Watched {
    fn buffers(&mut self) -> &mut dyn Buffers {
        self.inner.buffers()
    }

    fn transmit_output(&mut self, amount: usize, timeout: NextTimeout) -> Result<(), Error> {
        let timeout = self.trip.limit(timeout)?;
        self.inner.transmit_output(amount, timeout)
    }

    fn await_input(&mut self, timeout: NextTimeout) -> Result<bool, Error> {
        let timeout = self.trip.limit(timeout)?;
        self.inner.await_input(timeout)
    }

    // untested: only a connection that is kept for later is asked, and none is
    fn is_open(&mut self) -> bool {
        self.inner.is_open()
    }
}

#[cfg(test)]
pub(crate) mod tests;

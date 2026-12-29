//! The home network: which one this computer is in, and who else is.

use std::{
    io,
    net::{IpAddr, Ipv4Addr, UdpSocket},
};

use if_addrs::{IfAddr, Interface};

/// The place of this computer in its network.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Home {
    pub(crate) address: Ipv4Addr,
    mask: Ipv4Addr,
}

impl Home {
    /// Only this computer. For tests, and to try the page without a network.
    pub(crate) const ALONE: Self = Self {
        address: Ipv4Addr::LOCALHOST,
        mask: Ipv4Addr::new(255, 0, 0, 0),
    };

    #[cfg(test)]
    pub(crate) fn new(address: Ipv4Addr, mask: Ipv4Addr) -> Self {
        Self { address, mask }
    }

    /// The network that phones are in. `None` when there is none, as without Wi-Fi.
    pub(crate) fn find() -> io::Result<Option<Self>> {
        // untested: depends on the networks of the computer that runs the test
        Ok(choose(&if_addrs::get_if_addrs()?, way_out()))
    }

    /// Whether somebody is in the same network. A router can let others in from outside, and they
    /// keep their own address.
    pub(crate) fn has(&self, other: Ipv4Addr) -> bool {
        other & self.mask == self.address & self.mask && is_private(other)
    }

    /// Whether this computer still has this place. Not so after the Wi-Fi went, or when it is another one.
    pub fn is_there(&self) -> bool {
        // A system that does not say it is no reason to send everybody away.
        if_addrs::get_if_addrs().map_or(true, |interfaces| self.is_in(&interfaces))
    }

    fn is_in(&self, interfaces: &[Interface]) -> bool {
        let is_ours = |interface: &Interface| match &interface.addr {
            IfAddr::V4(it) => (it.ip, it.netmask) == (self.address, self.mask),
            IfAddr::V6(_) => false,
        };
        interfaces.iter().any(is_ours)
    }

    /// The network of an interface, when it can be one at home.
    fn of(interface: &Interface) -> Option<Self> {
        let IfAddr::V4(it) = &interface.addr else {
            return None;
        };
        // A VPN leads somewhere else, whatever its addresses look like.
        let is_home = !interface.is_p2p && !it.ip.is_loopback() && is_private(it.ip);
        is_home.then_some(Self {
            address: it.ip,
            mask: it.netmask,
        })
    }
}

/// Whether an address is one that no computer on the internet has.
fn is_private(address: Ipv4Addr) -> bool {
    address.is_private() || address.is_link_local() || address.is_loopback()
}

/// The network with the way out, or else the first one: virtual machines have networks as well, and the
/// system names these last.
fn choose(interfaces: &[Interface], way_out: Option<IpAddr>) -> Option<Home> {
    let homes = || interfaces.iter().filter_map(Home::of);
    let mut with_way_out = homes().filter(|home| Some(IpAddr::V4(home.address)) == way_out);
    with_way_out.next().or_else(|| homes().next())
}

/// The address from which this computer would reach the internet. Nothing is sent: connecting a UDP
/// socket only looks up the way, and nobody has this address, which is for examples in documents.
// untested: depends on the network of the computer that runs the test
fn way_out() -> Option<IpAddr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).ok()?;
    Some(socket.local_addr().ok()?.ip())
}

#[cfg(test)]
mod tests {
    use if_addrs::{IfOperStatus, Ifv4Addr, Ifv6Addr};

    use super::*;

    fn home(address: &str, mask: &str) -> Home {
        Home::new(address.parse().unwrap(), mask.parse().unwrap())
    }

    fn interface(addr: IfAddr, is_p2p: bool) -> Interface {
        Interface {
            name: "test".to_owned(),
            addr,
            index: None,
            oper_status: IfOperStatus::Up,
            is_p2p,
            mac_addr: None,
            #[cfg(windows)]
            adapter_name: String::new(),
        }
    }

    fn v4(address: &str, is_p2p: bool) -> Interface {
        let addr = Ifv4Addr {
            ip: address.parse().unwrap(),
            netmask: Ipv4Addr::new(255, 255, 255, 0),
            prefixlen: 24,
            broadcast: None,
        };
        interface(IfAddr::V4(addr), is_p2p)
    }

    #[test]
    fn only_the_same_network_is_home() {
        let small = home("192.168.1.5", "255.255.255.0");
        let large = home("10.1.2.3", "255.0.0.0");
        // As a system says it that does not know its network.
        let unknown = home("192.168.1.5", "0.0.0.0");
        for (home, address, expected) in [
            (small, "192.168.1.0", true),
            (small, "192.168.1.255", true),
            (small, "192.168.0.255", false),
            (small, "192.168.2.0", false),
            (small, "10.0.0.1", false),
            (small, "127.0.0.1", false),
            (small, "8.8.8.8", false),
            (large, "10.255.255.255", true),
            (large, "11.0.0.0", false),
            (unknown, "8.8.8.8", false),
            (Home::ALONE, "127.0.0.1", true),
            (Home::ALONE, "192.168.1.5", false),
        ] {
            let is_home = home.has(address.parse().unwrap());
            assert_eq!(is_home, expected, "{address} for {home:?}");
        }
    }

    #[test]
    fn addresses_of_the_internet_are_never_private() {
        for (address, expected) in [
            ("10.0.0.0", true),
            ("172.16.0.0", true),
            ("172.31.255.255", true),
            ("192.168.0.0", true),
            ("169.254.0.1", true),
            ("127.0.0.1", true),
            ("0.0.0.0", false),
            ("9.255.255.255", false),
            ("11.0.0.0", false),
            // Shared by the customers of a provider.
            ("100.64.0.1", false),
            ("172.15.255.255", false),
            ("172.32.0.0", false),
            ("192.169.0.0", false),
            ("224.0.0.251", false),
        ] {
            assert_eq!(is_private(address.parse().unwrap()), expected, "{address}");
        }
    }

    #[test]
    fn the_network_with_the_way_out_goes_first() {
        let v6 = Ifv6Addr {
            ip: "fe80::1".parse().unwrap(),
            netmask: "ffff::".parse().unwrap(),
            prefixlen: 16,
            broadcast: None,
        };
        let interfaces = [
            v4("127.0.0.1", false),
            interface(IfAddr::V6(v6), false),
            v4("203.0.113.7", false),
            // A VPN.
            v4("10.8.0.2", true),
            v4("192.168.1.5", false),
            v4("172.17.0.1", false),
        ];
        let choose = |interfaces: &[_], way_out: Option<&str>| {
            let way_out = way_out.map(|address| address.parse().unwrap());
            choose(interfaces, way_out).map(|home| home.address.to_string())
        };
        let wifi = Some("192.168.1.5".to_owned());
        assert_eq!(choose(&interfaces, Some("192.168.1.5")), wifi);
        assert_eq!(choose(&interfaces, Some("10.8.0.2")), wifi);
        assert_eq!(choose(&interfaces, None), wifi);
        let other = Some("172.17.0.1".to_owned());
        assert_eq!(choose(&interfaces, Some("172.17.0.1")), other);
        assert_eq!(choose(&interfaces[..4], Some("10.8.0.2")), None);
    }

    #[test]
    fn the_network_is_gone_when_the_address_or_the_mask_is_another_one() {
        let home = home("192.168.1.5", "255.255.255.0");
        let wide = Home {
            mask: Ipv4Addr::new(255, 255, 0, 0),
            ..home
        };
        let interfaces = [v4("127.0.0.1", false), v4("192.168.1.5", false)];
        assert!(home.is_in(&interfaces));
        assert!(!wide.is_in(&interfaces));
        assert!(!home.is_in(&interfaces[..1]));
        assert!(!home.is_in(&[v4("192.168.1.6", false)]));
        // Really asked: this computer has itself, and not an address for examples.
        assert!(Home::ALONE.is_there());
        let example = Ipv4Addr::new(192, 0, 2, 1);
        assert!(!Home::new(example, home.mask).is_there());
    }

    #[test]
    fn looking_for_the_network_never_fails() {
        // This computer may have none.
        let found = Home::find().unwrap();
        assert!(found.is_none_or(|home| home.has(home.address) && home != Home::ALONE));
    }
}

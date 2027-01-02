//! The home network: which one this computer is in, and who else is.

use std::net::{IpAddr, Ipv4Addr, UdpSocket};

use if_addrs::{IfAddr, Interface};

use crate::server::StartError;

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

    pub(crate) fn new(address: Ipv4Addr, mask: Ipv4Addr) -> Self {
        Self { address, mask }
    }

    /// The network that phones are in.
    pub(crate) fn find() -> Result<Self, StartError> {
        // untested: depends on the networks of the computer that runs the test
        choose(&if_addrs::get_if_addrs()?, way_out(), is_real)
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
/// system names these last. Only a real adapter counts, also when the way out is another one: that may be a VPN.
fn choose(
    interfaces: &[Interface],
    way_out: Option<IpAddr>,
    is_real: impl Fn(&Interface) -> bool,
) -> Result<Home, StartError> {
    let homes = |is_real: &dyn Fn(&Interface) -> bool| -> Vec<Home> {
        let interfaces = interfaces.iter().filter(|interface| is_real(interface));
        interfaces.filter_map(Home::of).collect()
    };
    let real = homes(&is_real);
    let with_way_out = |home: &&Home| Some(IpAddr::V4(home.address)) == way_out;
    match real.iter().find(with_way_out).or(real.first()) {
        Some(home) => Ok(*home),
        None if homes(&|_| true).is_empty() => Err(StartError::NoHomeNetwork),
        None => Err(StartError::UnknownNetwork),
    }
}

/// Whether an interface is an adapter for Wi-Fi or a cable, and not one that a program made. Most VPNs on Windows
/// look like a cable, with a private address and the way out, and only the system knows that there is none.
#[cfg(windows)]
fn is_real(interface: &Interface) -> bool {
    use windows::Win32::NetworkManagement::IpHelper::{GetIfEntry2, MIB_IF_ROW2};

    let mut row = MIB_IF_ROW2 {
        InterfaceIndex: interface.index.unwrap_or_default(),
        ..Default::default()
    };
    // SAFETY: the row is ours, and lives longer than the call.
    let result = unsafe { GetIfEntry2(&raw mut row) };
    // Who cannot be asked about is not trusted.
    result.is_ok() && is_adapter(row.Type, row.InterfaceAndOperStatusFlags._bitfield)
}

/// Elsewhere a VPN says that it leads to one other computer, which [`Home::of`] looks at.
#[cfg(not(windows))]
fn is_real(_: &Interface) -> bool {
    true
}

/// By the kind of an interface and the first of its flags, as Windows gives them. An adapter for OpenVPN has the kind
/// of a cable and even says that it has a plug, but not that it is hardware.
#[cfg(any(windows, test))]
fn is_adapter(kind: u32, flags: u8) -> bool {
    const CABLE: u32 = 6;
    const WIFI: u32 = 71;
    const IS_HARDWARE: u8 = 1;
    matches!(kind, CABLE | WIFI) && flags & IS_HARDWARE != 0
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
pub(crate) mod tests {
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

    pub(crate) fn interface_v4(address: &str, is_p2p: bool) -> Interface {
        let addr = Ifv4Addr {
            ip: address.parse().unwrap(),
            netmask: Ipv4Addr::new(255, 255, 255, 0),
            prefixlen: 24,
            broadcast: None,
        };
        interface(IfAddr::V4(addr), is_p2p)
    }

    pub(crate) fn interface_v6(address: &str, prefixlen: u8) -> Interface {
        let addr = Ifv6Addr {
            ip: address.parse().unwrap(),
            netmask: "ffff::".parse().unwrap(),
            prefixlen,
            broadcast: None,
        };
        interface(IfAddr::V6(addr), false)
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
        let interfaces = [
            interface_v4("127.0.0.1", false),
            interface_v6("fe80::1", 16),
            interface_v4("203.0.113.7", false),
            // A VPN.
            interface_v4("10.8.0.2", true),
            interface_v4("192.168.1.5", false),
            interface_v4("172.17.0.1", false),
        ];
        let choose = |interfaces: &[_], way_out: Option<&str>| {
            let way_out = way_out.map(|address| address.parse().unwrap());
            let home = choose(interfaces, way_out, |_| true);
            home.ok().map(|home| home.address.to_string())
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
    fn a_vpn_that_looks_like_a_cable_is_never_home() {
        // It has the way out and does not say that it leads to one other computer.
        let interfaces = [
            interface_v4("10.8.0.2", false),
            interface_v4("192.168.1.5", false),
        ];
        let vpn = interfaces[0].ip();
        let is_real = |interface: &Interface| interface.ip() != vpn;
        let found = choose(&interfaces, Some(vpn), is_real).unwrap();
        assert_eq!(found.address.to_string(), "192.168.1.5");
        // Without another one it does not guess, and says something else than without any network.
        let found = choose(&interfaces[..1], Some(vpn), is_real);
        assert!(matches!(found, Err(StartError::UnknownNetwork)));
        for interfaces in [&[][..], &[interface_v4("127.0.0.1", false)]] {
            let found = choose(interfaces, None, |_| true);
            assert!(matches!(found, Err(StartError::NoHomeNetwork)));
        }
    }

    #[test]
    fn only_hardware_for_wifi_or_a_cable_is_an_adapter() {
        const HARDWARE: u8 = 1;
        const HAS_PLUG: u8 = 1 << 2;
        for (name, kind, flags, expected) in [
            ("cable", 6, HARDWARE | HAS_PLUG, true),
            ("Wi-Fi", 71, HARDWARE | HAS_PLUG, true),
            ("OpenVPN", 6, HAS_PLUG, false),
            ("a switch for virtual machines", 6, 0, false),
            ("WireGuard", 53, 0, false),
            ("PPP", 23, 0, false),
            ("tunnel", 131, 0, false),
            ("mobile network", 243, HARDWARE | HAS_PLUG, false),
        ] {
            assert_eq!(is_adapter(kind, flags), expected, "{name}");
        }
    }

    /// The system is really asked here. The computer of the CI has a network of its own.
    #[cfg(windows)]
    #[test]
    fn windows_knows_which_adapters_are_real() {
        let interfaces = if_addrs::get_if_addrs().unwrap();
        let is_loopback = |interface: &&Interface| interface.is_loopback();
        let loopback = interfaces.iter().find(is_loopback).unwrap();
        assert!(!is_real(loopback));
        assert!(interfaces.iter().any(is_real));
        let mut unknown = loopback.clone();
        unknown.index = None;
        assert!(!is_real(&unknown));
    }

    #[cfg(not(windows))]
    #[test]
    fn elsewhere_only_the_kind_of_vpn_decides() {
        assert!(is_real(&interface_v4("192.168.1.5", false)));
    }

    #[test]
    fn the_network_is_gone_when_the_address_or_the_mask_is_another_one() {
        let home = home("192.168.1.5", "255.255.255.0");
        let wide = Home {
            mask: Ipv4Addr::new(255, 255, 0, 0),
            ..home
        };
        let interfaces = [
            interface_v4("127.0.0.1", false),
            interface_v4("192.168.1.5", false),
        ];
        assert!(home.is_in(&interfaces));
        assert!(!wide.is_in(&interfaces));
        assert!(!home.is_in(&interfaces[..1]));
        assert!(!home.is_in(&[interface_v4("192.168.1.6", false)]));
        // Really asked: this computer has itself, and not an address for examples.
        assert!(Home::ALONE.is_there());
        let example = Ipv4Addr::new(192, 0, 2, 1);
        assert!(!Home::new(example, home.mask).is_there());
    }

    #[test]
    fn looking_for_the_network_never_fails() {
        // This computer may have none.
        match Home::find() {
            Ok(home) => assert!(home.has(home.address) && home != Home::ALONE),
            Err(error) => assert!(!matches!(error, StartError::System(_)), "{error}"),
        }
    }
}

//! Where an address leads, as seen from this computer: to a device at home, to the internet, or to somewhere that a plugin has no
//! business with.

use std::{
    io,
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
};

use if_addrs::{IfAddr, Interface};

use crate::home::Home;

/// The networks that this computer is in at a moment.
#[derive(Clone, Debug)]
pub struct Nearby {
    /// As phones have it. `None` when no network is surely the one at home.
    home: Option<Home>,
    /// Each address of this computer, and how many of its bits are those of its network.
    own: Vec<(IpAddr, u8)>,
}

impl Nearby {
    /// Without an answer of the system nobody knows where an address leads, so that is an error.
    // untested: depends on the networks of the computer that runs the test
    pub fn look() -> io::Result<Self> {
        Ok(Self::of(&if_addrs::get_if_addrs()?, Home::find().ok()))
    }

    /// As on a computer with this one address, in a network with 256 of them. For tests.
    pub fn alone_at(address: Ipv4Addr) -> Self {
        Self {
            home: Some(Home::new(address, Ipv4Addr::new(255, 255, 255, 0))),
            own: vec![(address.into(), 24)],
        }
    }

    fn of(interfaces: &[Interface], home: Option<Home>) -> Self {
        let own = interfaces.iter().map(|interface| match &interface.addr {
            IfAddr::V4(it) => (it.ip.into(), it.prefixlen),
            IfAddr::V6(it) => (it.ip.into(), it.prefixlen),
        });
        let own = own.collect();
        Self { home, own }
    }

    /// Whether this is a device in the home network, and not this computer. Like the server for phones, it knows only IPv4.
    pub fn is_device(&self, address: IpAddr) -> bool {
        let IpAddr::V4(it) = address else {
            return false;
        };
        let is_own = it.is_loopback() || self.own.iter().any(|(own, _)| *own == address);
        !is_own && self.home.is_some_and(|home| home.has(it))
    }

    /// Whether this is on the internet. What is in a network of this computer is not, also when everybody could reach it: with
    /// IPv6, the devices at home have such addresses too.
    pub fn is_on_internet(&self, address: IpAddr) -> bool {
        let is_public = match address {
            IpAddr::V4(it) => is_public(it),
            IpAddr::V6(it) => match behind_nat64(it) {
                Some(it) => return self.is_on_internet(it.into()),
                None => is_public_v6(it),
            },
        };
        let is_near = |(own, bits): &(IpAddr, u8)| is_in_network(address, *own, *bits);
        is_public && !self.own.iter().any(is_near)
    }
}

fn is_in_network(address: IpAddr, own: IpAddr, bits: u8) -> bool {
    match (address, own) {
        (IpAddr::V4(one), IpAddr::V4(other)) => {
            // A system that does not know the network says 0, and that would be every address there is.
            let bits = if bits == 0 { 32 } else { bits };
            share(one.to_bits().into(), other.to_bits().into(), 32, bits)
        }
        (IpAddr::V6(one), IpAddr::V6(other)) => {
            // An address from a router can say 128 of them, and the devices next to it still share the first 64.
            let bits = if bits == 0 { 64 } else { bits.min(64) };
            share(one.to_bits(), other.to_bits(), 128, bits)
        }
        _ => false,
    }
}

/// Whether the first bits of two addresses are the same.
fn share(one: u128, other: u128, length: u8, bits: u8) -> bool {
    (one ^ other) >> length.saturating_sub(bits) == 0
}

/// Whether an address can be the one of a server. The others are for a home, a provider, documents, measurements, or for many
/// computers at once. The list is from the registry of IANA for special addresses.
fn is_public(address: Ipv4Addr) -> bool {
    let is_special = matches!(
        address.octets(),
        [0 | 10 | 127 | 224..=255, ..]
            | [100, 64..=127, ..]
            | [169, 254, ..]
            | [172, 16..=31, ..]
            | [192, 0, 0 | 2, _]
            | [192, 88, 99, _]
            | [192, 168, ..]
            | [198, 18 | 19, ..]
            | [198, 51, 100, _]
            | [203, 0, 113, _]
    );
    !is_special
}

/// The same for IPv6, which gives out only an eighth of its addresses so far. In those that begin with 2002, and with 2001:0,
/// there is another one of IPv4, which could be one at home.
fn is_public_v6(address: Ipv6Addr) -> bool {
    let is_special = matches!(
        address.segments(),
        [0x2001, 0..=0x1ff | 0xdb8, ..] | [0x2002, ..] | [0x3fff, 0..=0xfff, ..]
    );
    address.segments()[0] & 0xe000 == 0x2000 && !is_special
}

/// The address of IPv4 to which a network that has only IPv6 passes this one on. Every name leads to such an address there.
fn behind_nat64(address: Ipv6Addr) -> Option<Ipv4Addr> {
    let bits = address.to_bits();
    let is_passed_on = bits >> 32 == 0x0064_ff9b_0000_0000_0000_0000;
    is_passed_on.then(|| Ipv4Addr::from_bits(bits as u32))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::tests::{interface_v4, interface_v6};

    fn nearby() -> Nearby {
        let interfaces = [
            interface_v4("127.0.0.1", false),
            interface_v4("192.168.1.5", false),
            // A VPN.
            interface_v4("10.8.0.2", true),
            // A network in which every computer can be reached from everywhere.
            interface_v4("8.8.4.4", false),
            interface_v6("2a00:1:2:3::5", 128),
            interface_v6("2a00:9::5", 32),
        ];
        let home = Home::new(
            Ipv4Addr::new(192, 168, 1, 5),
            Ipv4Addr::new(255, 255, 255, 0),
        );
        Nearby::of(&interfaces, Some(home))
    }

    #[test]
    fn a_device_is_in_the_home_network_and_is_not_this_computer() {
        let nearby = nearby();
        for (address, expected) in [
            ("192.168.1.1", true),
            ("192.168.1.20", true),
            ("192.168.1.5", false),
            ("192.168.2.1", false),
            ("10.8.0.1", false),
            ("10.8.0.2", false),
            ("127.0.0.1", false),
            ("127.1.2.3", false),
            ("0.0.0.0", false),
            ("8.8.4.5", false),
            ("::1", false),
            ("::ffff:192.168.1.20", false),
            ("fe80::1", false),
            ("2a00:1:2:3::6", false),
        ] {
            let is_device = nearby.is_device(address.parse().unwrap());
            assert_eq!(is_device, expected, "{address}");
        }
        let nowhere = Nearby::of(&[interface_v4("192.168.1.5", false)], None);
        assert!(!nowhere.is_device("192.168.1.20".parse().unwrap()));
        let alone = Nearby::alone_at(Ipv4Addr::new(192, 168, 7, 5));
        assert!(alone.is_device("192.168.7.255".parse().unwrap()));
        assert!(!alone.is_device("192.168.7.5".parse().unwrap()));
        assert!(!alone.is_device("192.168.8.1".parse().unwrap()));
    }

    #[test]
    fn nothing_at_home_is_on_the_internet() {
        let nearby = nearby();
        for (address, expected) in [
            ("1.1.1.1", true),
            ("8.8.8.8", true),
            ("9.255.255.255", true),
            ("11.0.0.0", true),
            ("100.63.0.1", true),
            ("100.128.0.1", true),
            ("126.0.0.1", true),
            ("169.253.0.1", true),
            ("172.15.0.1", true),
            ("172.32.0.1", true),
            ("192.0.1.1", true),
            ("192.88.98.1", true),
            ("192.167.0.1", true),
            ("198.17.0.1", true),
            ("198.20.0.1", true),
            ("198.51.99.1", true),
            ("203.0.112.1", true),
            ("223.255.255.255", true),
            // In the network of this computer, and the computer itself.
            ("8.8.4.9", false),
            ("8.8.4.4", false),
            ("0.0.0.0", false),
            ("0.1.2.3", false),
            ("10.0.0.1", false),
            ("100.64.0.1", false),
            ("100.127.0.1", false),
            ("127.0.0.1", false),
            ("169.254.169.254", false),
            ("172.16.0.1", false),
            ("172.31.0.1", false),
            ("192.0.0.1", false),
            ("192.0.2.1", false),
            ("192.88.99.1", false),
            ("192.168.1.20", false),
            ("192.168.200.1", false),
            ("198.18.0.1", false),
            ("198.19.0.1", false),
            ("198.51.100.1", false),
            ("203.0.113.1", false),
            ("224.0.0.251", false),
            ("240.0.0.1", false),
            ("255.255.255.255", false),
            ("2606:4700::1111", true),
            ("2001:200::1", true),
            ("2001:db7::1", true),
            ("2001:db9::1", true),
            ("3fff:1000::1", true),
            ("2a00:1:2:4::1", true),
            ("2a00:a::1", true),
            // What is in the same network, whatever a system says of that.
            ("2a00:1:2:3::6", false),
            ("2a00:9:7::1", false),
            ("::", false),
            ("::1", false),
            ("::ffff:1.1.1.1", false),
            ("::1.1.1.1", false),
            ("1fff::1", false),
            ("4000::1", false),
            ("2001::1", false),
            ("2001:1ff::1", false),
            ("2001:db8::1", false),
            ("2002:c0a8:101::1", false),
            ("3fff:fff::1", false),
            ("fc00::1", false),
            ("fd12::1", false),
            ("fe80::1", false),
            ("ff02::1", false),
            // As a network gives them that has only IPv6.
            ("64:ff9b::1.1.1.1", true),
            ("64:ff9b::192.168.1.20", false),
            ("64:ff9b::8.8.4.9", false),
            ("64:ff9b:1::1.1.1.1", false),
        ] {
            let is_on_internet = nearby.is_on_internet(address.parse().unwrap());
            assert_eq!(is_on_internet, expected, "{address}");
        }
    }

    #[test]
    fn a_network_that_nobody_knows_is_only_this_computer() {
        let near = |address: &str, own: &str| {
            is_in_network(address.parse().unwrap(), own.parse().unwrap(), 0)
        };
        assert!(near("1.1.1.1", "1.1.1.1") && !near("1.1.1.0", "1.1.1.1"));
        assert!(near("2a00::1", "2a00::2") && !near("2a00:0:0:1::1", "2a00::2"));
        assert!(!near("1.1.1.1", "2a00::2"));
    }
}

use std::net::{Ipv4Addr, Ipv6Addr};

fn local() -> Ipv4Addr {
    Ipv4Addr::LOCALHOST
}

fn other() -> Ipv4Addr {
    Ipv4Addr::new(10, 0, 0, 1)
}

fn v6() -> Ipv6Addr {
    Ipv6Addr::new(0x2001, 0, 0, 0, 0, 0, 0, 1)
}

fn text() -> &'static str {
    "Ipv4Addr::new(127, 0, 0, 1)"
}
// Ipv4Addr::new(127, 0, 0, 1)

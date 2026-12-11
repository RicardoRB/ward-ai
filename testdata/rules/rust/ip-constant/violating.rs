use std::net::{Ipv4Addr, Ipv6Addr};

fn local() -> Ipv4Addr {
    Ipv4Addr::new(127, 0, 0, 1)
}

fn any() -> Ipv4Addr {
    Ipv4Addr::new(0, 0, 0, 0)
}

fn all() -> Ipv4Addr {
    Ipv4Addr::new(255, 255, 255, 255)
}

fn local6() -> Ipv6Addr {
    Ipv6Addr::new(0, 0, 0, 0, 0, 0, 0, 1)
}

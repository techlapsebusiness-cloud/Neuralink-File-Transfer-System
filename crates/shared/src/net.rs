//! Network utilities.

/// Non-loopback IPv4 addresses for LAN discovery and QUIC.
pub fn local_lan_addresses() -> Vec<String> {
    let mut addrs = Vec::new();
    if let Ok(interfaces) = if_addrs::get_if_addrs() {
        for iface in interfaces {
            if iface.is_loopback() {
                continue;
            }
            let ip = iface.addr.ip();
            if ip.is_ipv4() && !ip.is_loopback() {
                addrs.push(ip.to_string());
            }
        }
    }
    addrs.sort();
    addrs.dedup();
    addrs
}

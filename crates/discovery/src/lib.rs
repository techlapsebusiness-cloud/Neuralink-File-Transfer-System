//! LAN device discovery via mDNS with UDP multicast fallback.

pub mod engine;
pub mod multicast;

pub use engine::{
    is_foreign_duplicate, parse_mdns_service, DiscoveryControl, DiscoveryEngine, DiscoveryEvent,
};

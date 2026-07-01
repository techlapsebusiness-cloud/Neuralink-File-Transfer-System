use crate::app::DiscoveryUiStatus;

const SPINNER_FRAMES: [&str; 8] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧"];

pub fn spinner(tick: u64) -> &'static str {
    SPINNER_FRAMES[(tick / 3) as usize % SPINNER_FRAMES.len()]
}

pub fn animated_dots(tick: u64) -> &'static str {
    match (tick / 8) % 4 {
        0 => "",
        1 => ".",
        2 => "..",
        _ => "...",
    }
}

pub fn discovery_panel_title(status: DiscoveryUiStatus, tick: u64) -> String {
    match status {
        DiscoveryUiStatus::Online => {
            format!(" DEVICE DISCOVERY [ ● ONLINE {} ] ", spinner(tick))
        }
        DiscoveryUiStatus::Scanning => {
            format!(" DEVICE DISCOVERY [ ◎ SCAN PULSE {} ] ", spinner(tick))
        }
        DiscoveryUiStatus::Stopped => " DEVICE DISCOVERY [ ○ STOPPED ] ".to_string(),
    }
}

pub fn discovery_empty_message(status: DiscoveryUiStatus, tick: u64) -> String {
    match status {
        DiscoveryUiStatus::Online => {
            format!("Searching LAN{} — no peers detected", animated_dots(tick))
        }
        DiscoveryUiStatus::Scanning => {
            format!("Broadcasting mDNS + multicast{}", animated_dots(tick))
        }
        DiscoveryUiStatus::Stopped => "Discovery stopped — run scan start".to_string(),
    }
}

pub fn discovery_status_line(status: DiscoveryUiStatus, tick: u64) -> String {
    match status {
        DiscoveryUiStatus::Online => format!("DISCOVERY: ONLINE {}", spinner(tick)),
        DiscoveryUiStatus::Scanning => format!("DISCOVERY: SCANNING {}", spinner(tick)),
        DiscoveryUiStatus::Stopped => "DISCOVERY: STOPPED".to_string(),
    }
}

pub fn discovery_device_select_message(status: DiscoveryUiStatus, tick: u64) -> String {
    match status {
        DiscoveryUiStatus::Online | DiscoveryUiStatus::Scanning => {
            format!("Searching for devices{}...", animated_dots(tick))
        }
        DiscoveryUiStatus::Stopped => "Discovery stopped — scan start to find devices".to_string(),
    }
}

pub fn discovery_footer_badge(status: DiscoveryUiStatus, tick: u64) -> String {
    match status {
        DiscoveryUiStatus::Online => format!("Discovery: ONLINE {}", spinner(tick)),
        DiscoveryUiStatus::Scanning => format!("Discovery: SCAN PULSE {}", spinner(tick)),
        DiscoveryUiStatus::Stopped => "Discovery: STOPPED".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spinner_cycles() {
        assert_eq!(spinner(0), spinner(24));
        assert_ne!(spinner(0), spinner(3));
    }

    #[test]
    fn dots_cycle() {
        assert_eq!(animated_dots(0), "");
        assert_eq!(animated_dots(8), ".");
        assert_eq!(animated_dots(16), "..");
        assert_eq!(animated_dots(24), "...");
    }

    #[test]
    fn stopped_messages_mention_start() {
        assert!(discovery_empty_message(DiscoveryUiStatus::Stopped, 0).contains("scan start"));
        assert!(discovery_device_select_message(DiscoveryUiStatus::Stopped, 0).contains("scan start"));
    }
}

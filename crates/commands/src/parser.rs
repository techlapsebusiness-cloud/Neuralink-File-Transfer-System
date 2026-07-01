#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Send { paths: Vec<String>, target: String },
    Scan,
    ScanStop,
    ScanStart,
    Pair { target: String },
    PairAccept { code: String },
    ShowTransfers,
    Cancel { id: u64 },
    Resume { id: u64 },
    Pause { id: u64 },
    Devices,
    Identity,
    Name { nickname: String },
    Stats,
    Help,
    Clear,
    History,
    Pick,
    Mute,
    Theme { name: String },
    Quit,
    Unknown(String),
}

pub struct ParseResult {
    pub command: Command,
    pub raw: String,
}

pub struct CommandParser {
    aliases: Vec<(&'static str, &'static str)>,
}

impl CommandParser {
    pub fn new() -> Self {
        Self {
            aliases: vec![
                ("ls", "devices"),
                ("list", "devices"),
                ("transfer", "send"),
                ("cancel", "cancel"),
                ("exit", "quit"),
                ("q", "quit"),
            ],
        }
    }

    pub fn parse(&self, input: &str) -> ParseResult {
        let raw = input.trim().to_string();
        if raw.is_empty() {
            return ParseResult { command: Command::Unknown(String::new()), raw };
        }

        let expanded = self.expand_aliases(&raw);
        let lower = expanded.to_lowercase();
        let parts: Vec<&str> = expanded.split_whitespace().collect();

        let command = if lower.starts_with("send ") {
            self.parse_send(&expanded)
        } else if lower == "scan stop" {
            Command::ScanStop
        } else if lower == "scan start" || lower == "scan resume" {
            Command::ScanStart
        } else if lower == "scan" || lower == "scan network" {
            Command::Scan
        } else if lower.starts_with("pair accept ") {
            Command::PairAccept { code: parts.get(2).unwrap_or(&"").to_string() }
        } else if lower.starts_with("pair ") {
            Command::Pair { target: parts.get(1).unwrap_or(&"").to_string() }
        } else if lower == "show transfers" || lower == "transfers" {
            Command::ShowTransfers
        } else if lower.starts_with("cancel transfer ") {
            let id = parts.last().and_then(|s| s.parse().ok()).unwrap_or(0);
            Command::Cancel { id }
        } else if lower.starts_with("resume transfer ") {
            let id = parts.last().and_then(|s| s.parse().ok()).unwrap_or(0);
            Command::Resume { id }
        } else if lower.starts_with("pause transfer ") {
            let id = parts.last().and_then(|s| s.parse().ok()).unwrap_or(0);
            Command::Pause { id }
        } else if lower == "devices" {
            Command::Devices
        } else if lower == "identity" || lower == "whoami" {
            Command::Identity
        } else if lower.starts_with("name ") {
            Command::Name { nickname: parts[1..].join(" ") }
        } else if lower == "stats" {
            Command::Stats
        } else if lower == "help" || lower == "?" {
            Command::Help
        } else if lower == "clear" {
            Command::Clear
        } else if lower == "history" {
            Command::History
        } else if lower == "pick" || lower == "browse" || lower == "files" {
            Command::Pick
        } else if lower.starts_with("send") && (lower == "send" || lower.trim() == "send") {
            Command::Pick
        } else if lower == "mute" || lower == "unmute" {
            Command::Mute
        } else if lower.starts_with("theme ") {
            Command::Theme { name: parts.get(1).unwrap_or(&"jarvis").to_string() }
        } else if lower == "quit" || lower == "exit" {
            Command::Quit
        } else {
            Command::Unknown(raw.clone())
        };

        ParseResult { command, raw }
    }

    fn expand_aliases(&self, input: &str) -> String {
        let mut result = input.to_string();
        let first = input.split_whitespace().next().unwrap_or("");
        for (alias, full) in &self.aliases {
            if first.eq_ignore_ascii_case(alias) {
                result = result.replacen(alias, full, 1);
                break;
            }
        }
        result
    }

    /// Parse: `send movie.mp4 to workstation` or `send ./folder to akkoo-laptop`
    fn parse_send(&self, input: &str) -> Command {
        let lower = input.to_lowercase();
        let to_idx = lower.rfind(" to ").unwrap_or(lower.len());
        let send_part = &input[..to_idx.min(input.len())];
        let target_part = if to_idx < lower.len() { input[to_idx + 4..].trim() } else { "" };

        let paths_str = send_part
            .strip_prefix("send ")
            .or_else(|| send_part.strip_prefix("Send "))
            .unwrap_or(send_part)
            .trim();

        let paths: Vec<String> = paths_str.split_whitespace().map(|s| s.to_string()).collect();

        Command::Send { paths, target: target_part.to_string() }
    }

    pub fn help_text() -> &'static str {
        r#"NEURALINK COMMAND REFERENCE
─────────────────────────────
send <path> to <device>     Transfer file/folder
send / pick / F2            Open file navigator
scan                        Scan LAN for devices (discovery pulse)
scan start / scan resume    Resume discovery service
scan stop                   Pause discovery service
pair <device>               Initiate pairing (shows passphrase)
pair accept <code>          On receiver: accept incoming pair
devices                     List discovered nodes
identity                    Show this machine's device id and addresses
name <nickname>             Set a friendly device name visible on LAN
show transfers              Active transfer monitor
cancel transfer <id>        Cancel transfer
resume transfer <id>        Resume paused transfer
stats                       Network statistics
clear                       Clear event log
history                     Command history
mute                        Toggle audio
theme <name>                Switch UI theme
help                        Show this help
quit                        Exit system"#
    }

    pub fn fuzzy_suggest(&self, partial: &str) -> Vec<String> {
        const COMMANDS: &[&str] = &[
            "send",
            "scan",
            "scan stop",
            "scan start",
            "pair",
            "devices",
            "identity",
            "name",
            "show transfers",
            "cancel transfer",
            "resume transfer",
            "stats",
            "help",
            "clear",
            "quit",
        ];
        let p = partial.to_lowercase();
        COMMANDS.iter().filter(|c| c.starts_with(&p)).map(|s| s.to_string()).collect()
    }
}

impl Default for CommandParser {
    fn default() -> Self {
        Self::new()
    }
}

pub fn execute_hint(cmd: &Command) -> &'static str {
    match cmd {
        Command::Send { paths, target } if paths.is_empty() && target.is_empty() => {
            "Opening device picker — choose 1-9 to connect..."
        }
        Command::Send { .. } => "Initiating encrypted QUIC transfer...",
        Command::Scan => "Broadcasting discovery pulse via mDNS + multicast...",
        Command::ScanStop => "Pausing LAN discovery service...",
        Command::ScanStart => "Resuming LAN discovery service...",
        Command::Identity => "Reading local identity...",
        Command::Name { .. } => "Updating device nickname...",
        Command::Pair { .. } => "Opening secure pairing channel...",
        Command::PairAccept { .. } => "Armed to accept pairing passphrase...",
        Command::ShowTransfers => "Loading transfer matrix...",
        Command::Cancel { .. } => "Aborting transfer sequence...",
        Command::Resume { .. } => "Resuming from last checkpoint...",
        Command::Devices => "Querying node registry...",
        Command::Stats => "Aggregating telemetry...",
        Command::Help => "Displaying command matrix...",
        Command::Clear => "Purging event buffer...",
        Command::Pick => "Opening share wizard — pick a device first...",
        Command::Quit => "Shutting down NEURALINK systems...",
        _ => "Processing...",
    }
}

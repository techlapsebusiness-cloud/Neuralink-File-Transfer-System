use neuralink_commands::{Command, CommandParser};

#[test]
fn parse_send_natural_language() {
    let p = CommandParser::new();
    let r = p.parse("send movie.mp4 to workstation");
    assert_eq!(
        r.command,
        Command::Send { paths: vec!["movie.mp4".into()], target: "workstation".into() }
    );
}

#[test]
fn parse_send_folder() {
    let p = CommandParser::new();
    let r = p.parse("send ./folder to akkoo-laptop");
    assert_eq!(
        r.command,
        Command::Send { paths: vec!["./folder".into()], target: "akkoo-laptop".into() }
    );
}

#[test]
fn parse_cancel_transfer() {
    let p = CommandParser::new();
    let r = p.parse("cancel transfer 2");
    assert_eq!(r.command, Command::Cancel { id: 2 });
}

#[test]
fn fuzzy_suggest_scan() {
    let p = CommandParser::new();
    let s = p.fuzzy_suggest("sc");
    assert!(s.iter().any(|c| c.contains("scan")));
}

#[test]
fn parse_identity_command() {
    let p = CommandParser::new();
    assert_eq!(p.parse("identity").command, Command::Identity);
    assert_eq!(p.parse("whoami").command, Command::Identity);
}

#[test]
fn parse_scan_commands() {
    let p = CommandParser::new();
    assert_eq!(p.parse("scan").command, Command::Scan);
    assert_eq!(p.parse("scan stop").command, Command::ScanStop);
    assert_eq!(p.parse("scan start").command, Command::ScanStart);
    assert_eq!(p.parse("scan resume").command, Command::ScanStart);
}

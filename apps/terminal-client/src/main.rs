//! NEURALINK Terminal Transfer — main entry point.

use clap::Parser;
use crossterm::{
    event::{self, Event, KeyCode, KeyModifiers},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use neuralink_commands::Command;
use neuralink_core::NeuralinkRuntime;
use neuralink_logging;
use neuralink_ui::{draw, UiMode};
use ratatui::{backend::CrosstermBackend, Terminal};
use std::io::stdout;
use std::time::{Duration, Instant};
use tracing::error;

#[derive(Parser, Debug)]
#[command(name = "neuralink", about = "NEURALINK Terminal Transfer System")]
struct Cli {
    /// Enable debug logging
    #[arg(long, global = true)]
    debug: bool,

    /// Skip boot animation
    #[arg(long)]
    no_boot: bool,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    neuralink_logging::init_default(cli.debug)?;

    let mut runtime = NeuralinkRuntime::bootstrap(cli.debug).await?;
    runtime.start_services().await?;
    runtime.play_boot_sound();

    if cli.no_boot {
        runtime.write_ui(|ui| ui.boot_complete = true);
    }

    let result = run_tui(runtime).await;

    if let Err(e) = &result {
        error!(error = %e, "application error");
    }

    result
}

async fn run_tui(mut runtime: NeuralinkRuntime) -> anyhow::Result<()> {
    enable_raw_mode()?;
    let mut stdout = stdout();
    execute!(stdout, EnterAlternateScreen, event::EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let tick_rate = Duration::from_millis(16);
    let mut last_tick = Instant::now();
    let mut should_quit = false;

    loop {
        runtime.sync_ui_from_services();

        let term_size = terminal.size().unwrap_or(ratatui::layout::Size { width: 80, height: 24 });
        runtime.tick_matrix(term_size.width);

        runtime.write_ui(|ui| {
            ui.update_layout_mode(term_size.width, term_size.height);
        });

        let app = runtime.ui_app();
        terminal.draw(|f| draw(f, &app))?;

        let mode = app.state.ui_mode;

        let timeout = tick_rate.saturating_sub(last_tick.elapsed());
        if event::poll(timeout)? {
            if let Event::Key(key) = event::read()? {
                if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
                    if mode == UiMode::Dashboard {
                        should_quit = true;
                    }
                } else if key.code == KeyCode::Char('q')
                    && key.modifiers.contains(KeyModifiers::CONTROL)
                {
                    should_quit = true;
                } else if key.code == KeyCode::Esc && mode == UiMode::TransferHistory {
                    runtime.write_ui(|ui| ui.dismiss_overlay());
                } else if key.code == KeyCode::Esc && mode == UiMode::Dashboard {
                    should_quit = true;
                } else if mode != UiMode::Dashboard {
                    if let Err(e) = runtime.handle_ui_key(key).await {
                        runtime.write_ui(|ui| ui.log(neuralink_shared::LogLevel::Error, e.to_string()));
                    }
                } else {
                    match key.code {
                        KeyCode::F(2) => runtime.open_file_picker(),
                        KeyCode::Enter => {
                            let input = {
                                let ui = runtime.ui_state.read();
                                ui.command_input.clone()
                            };
                            runtime.write_ui(|ui| ui.command_input.clear());
                            if !input.trim().is_empty() {
                                match runtime.handle_command(&input).await {
                                    Ok(Some(Command::Quit)) => should_quit = true,
                                    Err(e) => runtime.write_ui(|ui| {
                                        ui.log(neuralink_shared::LogLevel::Error, e.to_string())
                                    }),
                                    _ => {}
                                }
                            }
                        }
                        KeyCode::Backspace => {
                            runtime.write_ui(|ui| {
                                ui.command_input.pop();
                            });
                        }
                        KeyCode::Up => {
                            if let Some(cmd) = {
                                let mut ui = runtime.ui_state.write();
                                ui.history_up()
                            } {
                                runtime.write_ui(|ui| ui.command_input = cmd);
                            }
                        }
                        KeyCode::Down => {
                            if let Some(cmd) = {
                                let mut ui = runtime.ui_state.write();
                                ui.history_down()
                            } {
                                runtime.write_ui(|ui| ui.command_input = cmd);
                            }
                        }
                        KeyCode::Char(c) => {
                            runtime.write_ui(|ui| ui.command_input.push(c));
                        }
                        _ => {}
                    }
                }
            }
        }

        if last_tick.elapsed() >= tick_rate {
            runtime.write_ui(|ui| {
                ui.tick += 1;
                ui.scanline_offset = (ui.scanline_offset + 1) % 8;
                if !ui.boot_complete {
                    ui.boot_frame += 1;
                    if ui.boot_frame >= 60 {
                        ui.boot_complete = true;
                    }
                }
            });
            last_tick = Instant::now();
        }

        if should_quit {
            break;
        }
    }

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen, event::DisableMouseCapture)?;
    terminal.show_cursor()?;

    let state = runtime.state.read();
    state.discovery.shutdown();

    Ok(())
}

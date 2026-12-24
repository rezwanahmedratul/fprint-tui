mod app;
mod fprintd;
mod messages;
mod model;
mod ui;

use std::env;
use std::io;
use std::panic;
use std::process;
use std::time::Duration;

use crossterm::event::{Event, EventStream};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use futures_util::StreamExt;
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;
use tokio::sync::mpsc;

use crate::app::App;
use crate::fprintd::{spawn_backend, BackendCommand};

const VERSION: &str = env!("CARGO_PKG_VERSION");

struct BackendGuard(mpsc::UnboundedSender<BackendCommand>);

impl Drop for BackendGuard {
    fn drop(&mut self) {
        let _ = self.0.send(BackendCommand::Shutdown);
    }
}

struct TerminalGuard;

impl TerminalGuard {
    fn enter() -> io::Result<(Self, Terminal<CrosstermBackend<io::Stdout>>)> {
        enable_raw_mode()?;
        let mut stdout = io::stdout();
        execute!(stdout, EnterAlternateScreen)?;
        let backend = CrosstermBackend::new(stdout);
        let terminal = Terminal::new(backend)?;
        Ok((Self, terminal))
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(io::stdout(), LeaveAlternateScreen);
    }
}

fn install_panic_hook() {
    let default_hook = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        let _ = disable_raw_mode();
        let _ = execute!(io::stdout(), LeaveAlternateScreen);
        default_hook(info);
    }));
}

fn print_help() {
    println!(
        "fprint-tui {VERSION}\n\
         An interactive terminal application for managing fprintd fingerprint slots.\n\n\
         USAGE:\n\
         \x20   fprint-tui [OPTIONS]\n\n\
         OPTIONS:\n\
         \x20   -h, --help       Print help information\n\
         \x20   -V, --version    Print version information\n\n\
         KEYBINDINGS:\n\
         \x20   ←/→, h/l         Switch Left Hand / Right Hand\n\
         \x20   ↑/↓, j/k         Move between Thumb and Little finger\n\
         \x20   Enter, e         Enroll or re-enroll selected finger\n\
         \x20   v                Verify selected finger\n\
         \x20   V                Verify any enrolled finger\n\
         \x20   d                Delete selected finger (confirm, default Cancel)\n\
         \x20   D                Delete all enrolled fingers (confirm, default Cancel)\n\
         \x20   R                Refresh / reconnect from fprintd\n\
         \x20   Esc              Cancel active scan or close modal\n\
         \x20   q, Ctrl+C        Exit cleanly"
    );
}

fn current_username() -> String {
    env::var("USER")
        .or_else(|_| env::var("LOGNAME"))
        .unwrap_or_else(|_| "root".to_string())
}

#[tokio::main]
async fn main() {
    let mut args = env::args().skip(1);
    if let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                print_help();
                return;
            }
            "-V" | "--version" => {
                println!("fprint-tui {VERSION}");
                return;
            }
            other => {
                eprintln!("Unknown argument: {other}\nRun 'fprint-tui --help' for usage.");
                process::exit(2);
            }
        }
    }

    install_panic_hook();

    let (_guard, mut terminal) = match TerminalGuard::enter() {
        Ok(pair) => pair,
        Err(err) => {
            eprintln!("Failed to initialize terminal: {err}");
            process::exit(1);
        }
    };

    let (event_tx, mut event_rx) = mpsc::unbounded_channel();
    let cmd_tx = spawn_backend(current_username(), event_tx);
    let _backend_guard = BackendGuard(cmd_tx.clone());
    let _ = cmd_tx.send(BackendCommand::Refresh);

    let mut app = App::new();
    let mut term_events = EventStream::new();

    loop {
        if let Err(err) = terminal.draw(|frame| ui::render(frame, &app)) {
            app.toast = Some(crate::app::Toast {
                kind: crate::app::ToastKind::Error,
                message: format!("Render error: {err}"),
            });
        }

        if app.should_quit {
            break;
        }

        tokio::select! {
            Some(Ok(term_ev)) = term_events.next() => {
                if let Event::Key(key) = term_ev
                    && key.kind == crossterm::event::KeyEventKind::Press
                {
                    let cmds = app.handle_key(key);
                    for cmd in cmds {
                        let _ = cmd_tx.send(cmd);
                    }
                }
            }
            Some(ev) = event_rx.recv() => {
                let cmds = app.handle_event(ev);
                for cmd in cmds {
                    let _ = cmd_tx.send(cmd);
                }
            }
            _ = tokio::signal::ctrl_c() => {
                app.should_quit = true;
                let _ = cmd_tx.send(BackendCommand::Shutdown);
                break;
            }
        }
    }

    // Give the backend worker a brief window to execute Stop + Release before process exit.
    let _ = cmd_tx.send(BackendCommand::Shutdown);
    let _ = tokio::time::timeout(Duration::from_millis(300), async {
        while let Some(ev) = event_rx.recv().await {
            if matches!(ev, crate::fprintd::FprintEvent::ClaimReleased) {
                break;
            }
        }
    })
    .await;
}

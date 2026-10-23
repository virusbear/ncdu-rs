use clap::Parser;
use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind, KeyModifiers},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ncdu_rs::app::{App, AppMode, ModalState};
use ncdu_rs::format::ColorMode;
use ncdu_rs::scanner::ScanOptions;
use ncdu_rs::ui;
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;
use std::io::{self, stdout};
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

#[derive(Parser, Debug)]
#[command(
    name = "ncdu-rs",
    about = "Fast, memory-efficient NCurses-like disk usage analyzer built with Ratatui",
    version
)]
struct Cli {
    /// Directory to scan (defaults to current working directory)
    #[arg(default_value = ".")]
    path: PathBuf,

    /// Do not cross filesystem boundaries
    #[arg(short = 'x', long = "one-file-system")]
    one_file_system: bool,

    /// Display apparent sizes by default instead of disk usage
    #[arg(short = 'a', long = "apparent-size")]
    apparent_size: bool,

    /// Color mode for size labels (quantile or classic)
    #[arg(long = "color-mode", value_enum, default_value_t = ColorMode::Quantile, ignore_case = true)]
    color_mode: ColorMode,

    /// Number of scanner worker threads
    #[arg(short = 't', long = "threads")]
    threads: Option<usize>,
}

fn main() -> io::Result<()> {
    let cli = Cli::parse();

    // Canonicalize or resolve target path
    let target_path = match std::fs::canonicalize(&cli.path) {
        Ok(p) => p,
        Err(_) => cli.path.clone(),
    };

    if !target_path.exists() {
        eprintln!("Error: Path '{}' does not exist.", target_path.display());
        std::process::exit(1);
    }

    let scan_options = ScanOptions {
        same_filesystem: cli.one_file_system,
        apparent_size_default: cli.apparent_size,
        color_mode: cli.color_mode,
        num_threads: cli.threads.unwrap_or_else(|| num_cpus::get().clamp(2, 16)),
    };

    // Setup safe panic hook to restore terminal
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic_info| {
        let _ = disable_raw_mode();
        let _ = execute!(stdout(), LeaveAlternateScreen);
        default_hook(panic_info);
    }));

    // Setup terminal
    enable_raw_mode()?;
    let mut stdout = stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut app = App::new(target_path, scan_options);

    let res = run_app(&mut terminal, &mut app);

    // Teardown terminal
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    if let Err(err) = res {
        eprintln!("Application error: {:?}", err);
    }

    Ok(())
}

fn run_app(terminal: &mut Terminal<CrosstermBackend<io::Stdout>>, app: &mut App) -> io::Result<()> {
    let mut needs_redraw = true;

    loop {
        let prev_mode = app.mode;
        let prev_status = app.status_message.is_some();
        app.tick();

        // If scanning completed and transitioned to browsing, or status message cleared, redraw
        if app.mode != prev_mode || (prev_status && app.status_message.is_none()) {
            needs_redraw = true;
        }

        if needs_redraw || app.mode == AppMode::Scanning {
            terminal.draw(|f| ui::draw(f, app))?;
            needs_redraw = false;
        }

        if app.mode == AppMode::Quitting {
            break;
        }

        // Determine poll timeout to eliminate wasteful idle CPU consumption:
        // - During scanning: poll with a 50ms timeout (20 FPS) for smooth animation and stats display.
        // - During browsing: poll until status message expiration if active, otherwise wait with a relaxed timeout.
        let timeout = if app.mode == AppMode::Scanning {
            Duration::from_millis(30)
        } else if let Some((_, timestamp)) = app.status_message {
            let elapsed = timestamp.elapsed();
            if elapsed < Duration::from_secs(4) {
                Duration::from_secs(4) - elapsed
            } else {
                Duration::from_millis(10)
            }
        } else {
            Duration::from_millis(500)
        };

        if event::poll(timeout)? {
            match event::read()? {
                Event::Key(key) => {
                    if key.kind == KeyEventKind::Press {
                        handle_key(terminal, app, key.code, key.modifiers)?;
                        needs_redraw = true;
                    }
                }
                Event::Resize(_, _) => {
                    needs_redraw = true;
                }
                _ => {}
            }
        } else {
            // Poll timed out
            if app.mode == AppMode::Scanning || app.status_message.is_some() {
                needs_redraw = true;
            }
        }
    }

    Ok(())
}

fn handle_key(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut App,
    code: KeyCode,
    modifiers: KeyModifiers,
) -> io::Result<()> {
    // Global Ctrl+C handler
    if modifiers.contains(KeyModifiers::CONTROL) && code == KeyCode::Char('c') {
        if app.mode == AppMode::Scanning {
            if let Some(handle) = &app.scanner_handle {
                handle.cancel();
            }
        } else {
            app.mode = AppMode::Quitting;
        }
        return Ok(());
    }

    // Modal key handling
    match &app.modal {
        ModalState::Help => match code {
            KeyCode::Char('q') | KeyCode::Esc | KeyCode::Char('?') | KeyCode::F(1) => {
                app.close_modal();
                return Ok(());
            }
            _ => return Ok(()),
        },
        ModalState::Info(_) => match code {
            KeyCode::Char('q') | KeyCode::Esc | KeyCode::Char('i') => {
                app.close_modal();
                return Ok(());
            }
            _ => return Ok(()),
        },
        ModalState::DeleteConfirm { .. } => match code {
            KeyCode::Char('y') | KeyCode::Char('Y') => {
                app.confirm_delete();
                return Ok(());
            }
            KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Char('q') | KeyCode::Esc => {
                app.close_modal();
                return Ok(());
            }
            _ => return Ok(()),
        },
        ModalState::FilterPrompt => match code {
            KeyCode::Enter => {
                app.close_modal();
                return Ok(());
            }
            KeyCode::Esc => {
                app.filter_text.clear();
                app.update_active_items();
                app.close_modal();
                return Ok(());
            }
            KeyCode::Backspace => {
                app.filter_text.pop();
                app.update_active_items();
                return Ok(());
            }
            KeyCode::Char(c) => {
                app.filter_text.push(c);
                app.update_active_items();
                return Ok(());
            }
            _ => return Ok(()),
        },
        ModalState::None => {}
    }

    // Scanning mode keys
    if app.mode == AppMode::Scanning {
        if matches!(code, KeyCode::Char('q') | KeyCode::Esc)
            && let Some(handle) = &app.scanner_handle
        {
            handle.cancel();
        }
        return Ok(());
    }

    // Browsing mode keys
    match code {
        KeyCode::Char('q') => {
            app.mode = AppMode::Quitting;
        }
        KeyCode::Up | KeyCode::Char('k') => {
            app.move_up();
        }
        KeyCode::Down | KeyCode::Char('j') => {
            app.move_down();
        }
        KeyCode::Enter | KeyCode::Right | KeyCode::Char('l') => {
            app.enter_directory();
        }
        KeyCode::Backspace | KeyCode::Left | KeyCode::Char('h') => {
            app.leave_directory();
        }
        KeyCode::PageUp => {
            let height = terminal.size()?.height.saturating_sub(6) as usize;
            app.page_up(height);
        }
        KeyCode::PageDown => {
            let height = terminal.size()?.height.saturating_sub(6) as usize;
            app.page_down(height);
        }
        KeyCode::Home => {
            app.move_home();
        }
        KeyCode::End | KeyCode::Char('G') => {
            app.move_end();
        }
        KeyCode::Char('g') => {
            if modifiers.contains(KeyModifiers::CONTROL) {
                app.cycle_graph_mode();
            } else {
                app.move_home();
            }
        }
        KeyCode::Char('d') => {
            app.prompt_delete();
        }
        KeyCode::Char('i') => {
            app.show_info();
        }
        KeyCode::Char('s') => {
            app.cycle_sort();
        }
        KeyCode::Char('S') => {
            app.toggle_sort_order();
        }
        KeyCode::Char('a') => {
            app.toggle_apparent_size();
        }
        KeyCode::Char('C') => {
            app.toggle_color_mode();
        }
        KeyCode::Char('c') => {
            if modifiers.contains(KeyModifiers::SHIFT) {
                app.toggle_color_mode();
            } else {
                app.cycle_graph_mode();
            }
        }
        KeyCode::Char('/') | KeyCode::Char('f') => {
            app.prompt_filter();
        }
        KeyCode::Char('r') => {
            app.rescan();
        }
        KeyCode::Char('b') => {
            spawn_shell(terminal, app)?;
        }
        KeyCode::Char('?') | KeyCode::F(1) => {
            app.show_help();
        }
        _ => {}
    }

    Ok(())
}

fn spawn_shell(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut App,
) -> io::Result<()> {
    let curr_dir_path = if let Some(tree) = &app.tree {
        tree.get_full_path(app.current_dir)
    } else {
        app.root_path.clone()
    };

    // Temporarily exit alternate screen and raw mode
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;

    let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".to_string());
    println!("Spawning subshell ({}) in {}", shell, curr_dir_path.display());
    println!("Type 'exit' to return to ncdu-rs.\n");

    let status = Command::new(&shell)
        .current_dir(&curr_dir_path)
        .status();

    if let Err(e) = status {
        eprintln!("Failed to spawn shell: {}", e);
    }

    // Re-enter raw mode and alternate screen
    enable_raw_mode()?;
    execute!(terminal.backend_mut(), EnterAlternateScreen)?;
    terminal.clear()?;

    Ok(())
}

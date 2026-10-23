use std::sync::atomic::Ordering;

use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Direction, Layout};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, Paragraph};

use crate::app::App;
use crate::format::{format_count, format_size};

const SPINNER_FRAMES: &[&str] = &["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
const MAX_POPUP_WIDTH: u16 = 72;
const MAX_POPUP_HEIGHT: u16 = 14;
const PATH_PREFIX_PADDING: u16 = 18;
const MIN_RATE_CALCULATION_SECS: f64 = 0.05;

/// Renders the scan-in-progress modal dialog centered on the terminal frame.
pub fn draw_scanning(frame: &mut Frame, app: &App) {
    let area = frame.area();

    // Center dialog in screen
    let popup_width = MAX_POPUP_WIDTH.min(area.width.saturating_sub(4));
    let popup_height = MAX_POPUP_HEIGHT.min(area.height.saturating_sub(2));

    let vertical_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(area.height.saturating_sub(popup_height) / 2),
            Constraint::Length(popup_height),
            Constraint::Min(0),
        ])
        .split(area);

    let horizontal_layout = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Length(area.width.saturating_sub(popup_width) / 2),
            Constraint::Length(popup_width),
            Constraint::Min(0),
        ])
        .split(vertical_layout[1]);

    let dialog_area = horizontal_layout[1];

    frame.render_widget(Clear, dialog_area);

    let block = Block::default()
        .title(" ncdu-rs: Scanning in progress... ")
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(Color::Cyan));

    let inner = block.inner(dialog_area);
    frame.render_widget(block, dialog_area);

    let (files, dirs, size, apparent, errors, current_path, elapsed_sec, spinner_char) =
        if let Some(s) = app.scan_stats.as_ref() {
            let f = s.files_count.load(Ordering::Relaxed);
            let d = s.dirs_count.load(Ordering::Relaxed);
            let sz = s.total_size.load(Ordering::Relaxed);
            let app_sz = s.total_apparent.load(Ordering::Relaxed);
            let errs = s.errors_count.load(Ordering::Relaxed);
            let path = s.get_current_path();
            let elapsed_duration = s.start_time.elapsed();
            let elapsed = elapsed_duration.as_secs_f64();
            let frame_idx = (elapsed_duration.as_millis() / 100) as usize % SPINNER_FRAMES.len();
            (f, d, sz, app_sz, errs, path, elapsed, SPINNER_FRAMES[frame_idx])
        } else {
            (0, 0, 0, 0, 0, String::new(), 0.0, "⠋")
        };

    let rate = if elapsed_sec > MIN_RATE_CALCULATION_SECS {
        ((files + dirs) as f64 / elapsed_sec).round() as u64
    } else {
        0
    };

    let mut path_display = current_path;
    let max_path_len = inner.width.saturating_sub(PATH_PREFIX_PADDING) as usize;
    if path_display.len() > max_path_len && max_path_len > 3 {
        let target_bytes = max_path_len - 3;
        let start_idx = path_display
            .char_indices()
            .map(|(idx, _)| idx)
            .find(|&idx| path_display.len() - idx <= target_bytes)
            .unwrap_or(0);
        path_display = format!("...{}", &path_display[start_idx..]);
    }

    let lines = vec![
        Line::from(vec![
            Span::styled(format!(" {spinner_char} "), Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
            Span::styled("Scanning: ", Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
            Span::styled(path_display, Style::default().fg(Color::Cyan)),
        ]),
        Line::from(""),
        Line::from(vec![
            Span::raw(" Total items: "),
            Span::styled(format_count(files + dirs), Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)),
            Span::raw(format!(" ({} files, {} dirs)", format_count(files), format_count(dirs))),
        ]),
        Line::from(vec![
            Span::raw(" Disk usage:  "),
            Span::styled(format_size(size, true), Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
            Span::raw("   Apparent: "),
            Span::styled(format_size(apparent, true), Style::default().fg(Color::White)),
        ]),
        Line::from(vec![
            Span::raw(" Scan rate:   "),
            Span::styled(format!("{} items/s", format_count(rate)), Style::default().fg(Color::Blue)),
            Span::raw(format!("   Elapsed: {elapsed_sec:.1}s")),
        ]),
        Line::from(vec![
            Span::raw(" Errors:      "),
            if errors > 0 {
                Span::styled(format!("{errors}"), Style::default().fg(Color::Red).add_modifier(Modifier::BOLD))
            } else {
                Span::styled("0", Style::default().fg(Color::DarkGray))
            },
        ]),
        Line::from(""),
        Line::from(vec![
            Span::styled(" Press ", Style::default().fg(Color::DarkGray)),
            Span::styled("q", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
            Span::styled(" to abort and browse scanned partial tree", Style::default().fg(Color::DarkGray)),
        ]),
    ];

    let paragraph = Paragraph::new(lines);
    frame.render_widget(paragraph, inner);
}

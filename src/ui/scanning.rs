use crate::app::App;
use crate::format::{format_count, format_size};
use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Direction, Layout};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, Paragraph};
use std::sync::atomic::Ordering;

const SPINNER_FRAMES: &[&str] = &["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

pub fn draw_scanning(frame: &mut Frame, app: &App) {
    let area = frame.area();

    // Center dialog in screen
    let popup_width = 72.min(area.width.saturating_sub(4));
    let popup_height = 14.min(area.height.saturating_sub(2));

    let vertical_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length((area.height.saturating_sub(popup_height)) / 2),
            Constraint::Length(popup_height),
            Constraint::Min(0),
        ])
        .split(area);

    let horizontal_layout = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Length((area.width.saturating_sub(popup_width)) / 2),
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

    let stats = app.scan_stats.as_ref();
    let (files, dirs, size, apparent, errors, current_path, elapsed_sec, spinner_char) = if let Some(s) = stats {
        let f = s.files_count.load(Ordering::Relaxed);
        let d = s.dirs_count.load(Ordering::Relaxed);
        let sz = s.total_size.load(Ordering::Relaxed);
        let app_sz = s.total_apparent.load(Ordering::Relaxed);
        let errs = s.errors_count.load(Ordering::Relaxed);
        let path = s.get_current_path();
        let elapsed = s.start_time.elapsed().as_secs_f64();
        let frame_idx = (elapsed * 10.0) as usize % SPINNER_FRAMES.len();
        (f, d, sz, app_sz, errs, path, elapsed, SPINNER_FRAMES[frame_idx])
    } else {
        (0, 0, 0, 0, 0, String::new(), 0.0, "⠋")
    };

    let rate = if elapsed_sec > 0.05 {
        ((files + dirs) as f64 / elapsed_sec).round() as u64
    } else {
        0
    };

    let mut path_display = current_path;
    let max_path_len = (inner.width.saturating_sub(18)) as usize;
    if path_display.len() > max_path_len && max_path_len > 3 {
        path_display = format!("...{}", &path_display[path_display.len() - (max_path_len - 3)..]);
    }

    let lines = vec![
        Line::from(vec![
            Span::styled(format!(" {} ", spinner_char), Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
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
            Span::raw(format!("   Elapsed: {:.1}s", elapsed_sec)),
        ]),
        Line::from(vec![
            Span::raw(" Errors:      "),
            if errors > 0 {
                Span::styled(format!("{}", errors), Style::default().fg(Color::Red).add_modifier(Modifier::BOLD))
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

use crate::app::{App, ModalState};
use crate::format::{format_count, format_size};
use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, Paragraph, Wrap};

fn centered_rect(width_pct: u16, height_pct: u16, r: Rect) -> Rect {
    let popup_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - height_pct) / 2),
            Constraint::Percentage(height_pct),
            Constraint::Percentage((100 - height_pct) / 2),
        ])
        .split(r);

    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - width_pct) / 2),
            Constraint::Percentage(width_pct),
            Constraint::Percentage((100 - width_pct) / 2),
        ])
        .split(popup_layout[1])[1]
}

pub fn draw_help_modal(frame: &mut Frame, _app: &App) {
    let area = centered_rect(75, 80, frame.area());
    frame.render_widget(Clear, area);

    let block = Block::default()
        .title(" Help: Keybindings & Controls ")
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(Color::Cyan));

    let inner = block.inner(area);
    frame.render_widget(block, area);

    let help_items = vec![
        ("↑ / k", "Move cursor up"),
        ("↓ / j", "Move cursor down"),
        ("Enter / → / l", "Enter directory"),
        ("Backspace / ← / h", "Leave directory (go to parent)"),
        ("Home / g", "Jump to first item"),
        ("End / G", "Jump to last item"),
        ("PageUp / PageDown", "Scroll full page"),
        ("d", "Delete selected file or directory"),
        ("i", "Show detailed item info & memory statistics"),
        ("s", "Cycle sort (Disk Size -> Name -> Items -> Apparent)"),
        ("S", "Toggle sort order (Ascending / Descending)"),
        ("a", "Toggle apparent size vs allocated disk usage"),
        ("C", "Toggle color mode (Quantile / Classic thresholds)"),
        ("c", "Cycle graph mode ([####], ████, Pct+Bar, None)"),
        ("/ or f", "Filter items by name / regex in current view"),
        ("r", "Rescan current directory from disk"),
        ("b", "Spawn subshell ($SHELL) in current directory"),
        ("? / F1", "Toggle this help screen"),
        ("q / Esc", "Close modal / Quit application"),
    ];

    let mut lines = Vec::new();
    lines.push(Line::from(vec![
        Span::styled("Keys", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
        Span::raw("                "),
        Span::styled("Description", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
    ]));
    lines.push(Line::from("─".repeat(inner.width as usize)));

    for (key, desc) in help_items {
        lines.push(Line::from(vec![
            Span::styled(format!("{:20}", key), Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)),
            Span::styled(desc, Style::default().fg(Color::White)),
        ]));
    }

    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        "Press [q] or [Esc] or [?] to close help",
        Style::default().fg(Color::DarkGray).add_modifier(Modifier::ITALIC),
    )));

    let para = Paragraph::new(lines).wrap(Wrap { trim: true });
    frame.render_widget(para, inner);
}

pub fn draw_info_modal(frame: &mut Frame, app: &App) {
    let ModalState::Info(node_id) = app.modal else { return };
    let tree = match &app.tree {
        Some(t) => t,
        None => return,
    };
    let node = match tree.get_node(node_id) {
        Some(n) => n,
        None => return,
    };

    let area = centered_rect(70, 60, frame.area());
    frame.render_widget(Clear, area);

    let block = Block::default()
        .title(" Item Details & Diagnostics ")
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(Color::Green));

    let inner = block.inner(area);
    frame.render_widget(block, area);

    let full_path = tree.get_full_path(node_id);
    let (node_mem, str_mem) = tree.memory_usage();

    let lines = vec![
        Line::from(vec![
            Span::styled("Name:          ", Style::default().fg(Color::Yellow)),
            Span::styled(tree.get_name(node_id), Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
        ]),
        Line::from(vec![
            Span::styled("Full Path:     ", Style::default().fg(Color::Yellow)),
            Span::styled(full_path.to_string_lossy(), Style::default().fg(Color::Cyan)),
        ]),
        Line::from(vec![
            Span::styled("Type:          ", Style::default().fg(Color::Yellow)),
            if node.is_dir() {
                if node.is_excluded() {
                    Span::styled("Directory (Excluded / Cross-FS)", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))
                } else {
                    Span::styled("Directory", Style::default().fg(Color::LightCyan).add_modifier(Modifier::BOLD))
                }
            } else if node.is_symlink() {
                Span::styled("Symbolic Link", Style::default().fg(Color::Magenta))
            } else {
                Span::styled("Regular File", Style::default().fg(Color::White))
            },
        ]),
        Line::from(vec![
            Span::styled("Disk Usage:    ", Style::default().fg(Color::Yellow)),
            Span::styled(format!("{} ({} bytes)", format_size(node.size, true), node.size), Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)),
        ]),
        Line::from(vec![
            Span::styled("Apparent Size: ", Style::default().fg(Color::Yellow)),
            Span::styled(format!("{} ({} bytes)", format_size(node.apparent_size, true), node.apparent_size), Style::default().fg(Color::White)),
        ]),
        Line::from(vec![
            Span::styled("Subtree Items: ", Style::default().fg(Color::Yellow)),
            Span::styled(format_count(node.items), Style::default().fg(Color::White)),
        ]),
        Line::from(vec![
            Span::styled("Flags:         ", Style::default().fg(Color::Yellow)),
            Span::styled(format!("{:?}", node.flags), Style::default().fg(Color::DarkGray)),
        ]),
        Line::from(""),
        Line::from(vec![
            Span::styled("Total Tree In-Memory: ", Style::default().fg(Color::Blue).add_modifier(Modifier::BOLD)),
            Span::styled(
                format!("{} (Nodes: {}, Strings: {})", format_size((node_mem + str_mem) as u64, true), format_size(node_mem as u64, true), format_size(str_mem as u64, true)),
                Style::default().fg(Color::Cyan),
            ),
        ]),
        Line::from(""),
        Line::from(Span::styled(
            "Press [q] or [Esc] or [i] to close info",
            Style::default().fg(Color::DarkGray).add_modifier(Modifier::ITALIC),
        )),
    ];

    let para = Paragraph::new(lines).wrap(Wrap { trim: true });
    frame.render_widget(para, inner);
}

pub fn draw_delete_modal(frame: &mut Frame, app: &App) {
    let (_name, path, is_dir) = match &app.modal {
        ModalState::DeleteConfirm {
            name,
            path,
            is_dir,
            ..
        } => (name, path, *is_dir),
        _ => return,
    };

    let area = centered_rect(65, 35, frame.area());
    frame.render_widget(Clear, area);

    let block = Block::default()
        .title(" Confirm Permanent Deletion ")
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .border_style(Style::default().fg(Color::Red));

    let inner = block.inner(area);
    frame.render_widget(block, area);

    let target_type = if is_dir { "DIRECTORY and all its contents" } else { "file" };

    let lines = vec![
        Line::from(vec![
            Span::styled(" WARNING: ", Style::default().bg(Color::Red).fg(Color::White).add_modifier(Modifier::BOLD)),
            Span::styled(format!(" Are you sure you want to permanently delete this {}?", target_type), Style::default().fg(Color::LightRed).add_modifier(Modifier::BOLD)),
        ]),
        Line::from(""),
        Line::from(vec![
            Span::styled(" Target: ", Style::default().fg(Color::Yellow)),
            Span::styled(path.to_string_lossy(), Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
        ]),
        Line::from(""),
        Line::from(vec![
            Span::styled(" [y] ", Style::default().bg(Color::Red).fg(Color::White).add_modifier(Modifier::BOLD)),
            Span::styled(" Yes, delete permanently    ", Style::default().fg(Color::White)),
            Span::styled(" [n / Esc] ", Style::default().bg(Color::DarkGray).fg(Color::White).add_modifier(Modifier::BOLD)),
            Span::styled(" Cancel", Style::default().fg(Color::White)),
        ]),
    ];

    let para = Paragraph::new(lines).wrap(Wrap { trim: true });
    frame.render_widget(para, inner);
}

pub fn draw_filter_modal(frame: &mut Frame, app: &App) {
    let area = centered_rect(60, 20, frame.area());
    frame.render_widget(Clear, area);

    let block = Block::default()
        .title(" Filter Items in Current Directory ")
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(Color::Yellow));

    let inner = block.inner(area);
    frame.render_widget(block, area);

    let lines = vec![
        Line::from(vec![
            Span::styled(" Pattern / Regex: ", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
            Span::styled(&app.filter_text, Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
            Span::styled("█", Style::default().fg(Color::Cyan)),
        ]),
        Line::from(""),
        Line::from(vec![
            Span::styled(
                format!(
                    " Matching items: {}",
                    app.active_items
                        .iter()
                        .filter(|i| matches!(i, crate::app::DirEntry::Node(_)))
                        .count()
                ),
                Style::default().fg(Color::Green),
            ),
        ]),
        Line::from(""),
        Line::from(vec![
            Span::styled(" [Enter] ", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
            Span::styled("Confirm filter  ", Style::default().fg(Color::DarkGray)),
            Span::styled(" [Esc] ", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
            Span::styled("Clear / Close", Style::default().fg(Color::DarkGray)),
        ]),
    ];

    let para = Paragraph::new(lines);
    frame.render_widget(para, inner);
}

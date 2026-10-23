use crate::app::{App, DirEntry};
use crate::format::{format_count, format_size, render_graph_bar};
use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{
    Block, BorderType, Borders, Cell, Paragraph, Row, Scrollbar, ScrollbarOrientation,
    ScrollbarState, Table, TableState,
};

pub fn draw_browser(frame: &mut Frame, app: &App) {
    let area = frame.area();

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // Header bar
            Constraint::Min(5),    // Main table list
            Constraint::Length(4), // Footer / status bar (2 lines inner)
        ])
        .split(area);

    let (header_area, list_area, footer_area) = (chunks[0], chunks[1], chunks[2]);

    draw_header(frame, app, header_area);
    draw_list(frame, app, list_area);
    draw_footer(frame, app, footer_area);
}

fn draw_header(frame: &mut Frame, app: &App, area: Rect) {
    let tree = match &app.tree {
        Some(t) => t,
        None => return,
    };

    let curr_path = tree.get_full_path(app.current_dir);
    let curr_path_str = curr_path.to_string_lossy();

    let curr_node = tree.get_node(app.current_dir);
    let (total_sz, total_app, total_items) = match curr_node {
        Some(n) => (n.size, n.apparent_size, n.items),
        None => (0, 0, 0),
    };

    let sz_str = if app.apparent_size_mode {
        format!("Apparent: {}", format_size(total_app, true))
    } else {
        format!("Disk: {}", format_size(total_sz, true))
    };

    let sort_label = format!("Sort: {} {}", app.sort_by.label(), app.sort_order.symbol());

    let mut title_spans = vec![
        Span::styled(" ncdu-rs ", Style::default().fg(Color::Black).bg(Color::Cyan).add_modifier(Modifier::BOLD)),
        Span::raw(" "),
        Span::styled(curr_path_str.to_string(), Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
    ];

    if !app.filter_text.is_empty() {
        title_spans.push(Span::styled(
            format!(" [Filter: {}]", app.filter_text),
            Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
        ));
    }

    let right_info = format!("{} | {} items | {} ", sz_str, format_count(total_items), sort_label);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(Color::DarkGray));

    let inner = block.inner(area);
    frame.render_widget(block, area);

    let header_layout = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Min(10), Constraint::Length(right_info.len() as u16 + 2)])
        .split(inner);

    let left_para = Paragraph::new(Line::from(title_spans));
    let right_para = Paragraph::new(Line::from(Span::styled(right_info, Style::default().fg(Color::Cyan))))
        .alignment(Alignment::Right);

    frame.render_widget(left_para, header_layout[0]);
    frame.render_widget(right_para, header_layout[1]);
}

fn draw_list(frame: &mut Frame, app: &App, area: Rect) {
    let tree = match &app.tree {
        Some(t) => t,
        None => return,
    };

    // Calculate maximum child size for relative bar graph
    let max_child_size = app
        .active_items
        .iter()
        .filter_map(|&item| match item {
            DirEntry::Node(id) => tree.get_node(id),
            DirEntry::Parent => None,
        })
        .map(|n| if app.apparent_size_mode { n.apparent_size } else { n.size })
        .max()
        .unwrap_or(1)
        .max(1);

    // Table column widths
    // [flag: 2] [size: 11] [graph: 14] [items: 8] [name: min]
    let header_row = Row::new(vec![
        Cell::from("  "),
        Cell::from(if app.apparent_size_mode { "Apparent ▼" } else { "Disk Size ▼" })
            .style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
        Cell::from("  Percentage  ")
            .style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
        Cell::from(" Items ")
            .style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
        Cell::from(" Name ")
            .style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
    ])
    .style(Style::default().bg(Color::Rgb(30, 30, 40)))
    .height(1);

    let rows: Vec<Row> = app
        .active_items
        .iter()
        .enumerate()
        .map(|(idx, &item)| {
            let is_selected = idx == app.selected_index;

            let (flag_str, size_str, bar_str, items_str, display_name, name_style, size_style) =
                match item {
                    DirEntry::Parent => (
                        "/",
                        "".to_string(),
                        "".to_string(),
                        "".to_string(),
                        "/..".to_string(),
                        Style::default()
                            .fg(Color::LightCyan)
                            .add_modifier(Modifier::BOLD),
                        Style::default(),
                    ),
                    DirEntry::Node(id) => {
                        let node = tree.get_node(id).unwrap();
                        let name = tree.get_name(id);

                        let node_size = if app.apparent_size_mode {
                            node.apparent_size
                        } else {
                            node.size
                        };

                        let fraction = node_size as f64 / max_child_size as f64;
                        let bar = render_graph_bar(fraction, 10, app.graph_mode);

                        let (flag, name_st) = if node.is_error() {
                            ("!", Style::default().fg(Color::Red).add_modifier(Modifier::BOLD))
                        } else if node.is_excluded() {
                            (">", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))
                        } else if node.is_dir() {
                            ("/", Style::default().fg(Color::LightCyan).add_modifier(Modifier::BOLD))
                        } else if node.is_symlink() {
                            ("@", Style::default().fg(Color::Magenta))
                        } else if node.is_hardlink_shared() {
                            ("H", Style::default().fg(Color::DarkGray))
                        } else {
                            (" ", Style::default().fg(Color::White))
                        };

                        let size_st = if node_size >= 1024 * 1024 * 1024 {
                            Style::default().fg(Color::LightRed).add_modifier(Modifier::BOLD)
                        } else if node_size >= 1024 * 1024 * 50 {
                            Style::default().fg(Color::Yellow)
                        } else {
                            Style::default().fg(Color::Green)
                        };

                        let items = if node.is_dir() {
                            format_count(node.items)
                        } else {
                            "1".to_string()
                        };

                        let disp_name = if node.is_dir() {
                            format!("{}/", name)
                        } else {
                            name.to_string()
                        };

                        (
                            flag,
                            format_size(node_size, true),
                            bar,
                            items,
                            disp_name,
                            name_st,
                            size_st,
                        )
                    }
                };

            let row_cells = vec![
                Cell::from(flag_str).style(Style::default().fg(Color::DarkGray)),
                Cell::from(format!("{:>10}", size_str)).style(size_style),
                Cell::from(format!("{:^14}", bar_str)).style(Style::default().fg(Color::Cyan)),
                Cell::from(format!("{:>7}", items_str)).style(Style::default().fg(Color::DarkGray)),
                Cell::from(display_name).style(name_style),
            ];

            let row = Row::new(row_cells).height(1);

            if is_selected {
                row.style(
                    Style::default()
                        .bg(Color::Rgb(50, 70, 110))
                        .fg(Color::White)
                        .add_modifier(Modifier::BOLD),
                )
            } else if idx % 2 == 1 {
                row.style(Style::default().bg(Color::Rgb(18, 18, 24)))
            } else {
                row
            }
        })
        .collect();

    let widths = [
        Constraint::Length(2),
        Constraint::Length(12),
        Constraint::Length(16),
        Constraint::Length(9),
        Constraint::Min(20),
    ];

    let table = Table::new(rows, widths)
        .header(header_row)
        .block(
            Block::default()
                .borders(Borders::LEFT | Borders::RIGHT)
                .border_style(Style::default().fg(Color::DarkGray)),
        );

    let mut state = TableState::default();
    state.select(Some(app.selected_index));
    frame.render_stateful_widget(table, area, &mut state);

    // Scrollbar
    let total_items = app.active_items.len();
    if total_items > 0 {
        let mut scrollbar_state = ScrollbarState::new(total_items).position(app.selected_index);
        let scrollbar = Scrollbar::new(ScrollbarOrientation::VerticalRight)
            .begin_symbol(Some("▲"))
            .end_symbol(Some("▼"));
        frame.render_stateful_widget(scrollbar, area, &mut scrollbar_state);
    }
}

fn draw_footer(frame: &mut Frame, app: &App, area: Rect) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(Color::DarkGray));

    let inner = block.inner(area);
    frame.render_widget(block, area);

    let selected_line = match app.selected_entry() {
        Some(DirEntry::Parent) => Line::from(vec![
            Span::styled(" Item: ", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
            Span::styled("/..", Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
            Span::styled(" (Parent directory)", Style::default().fg(Color::DarkGray)),
        ]),
        Some(DirEntry::Node(selected_id)) => {
            if let Some(tree) = &app.tree {
                if let Some(node) = tree.get_node(selected_id) {
                    let name = tree.get_name(selected_id);
                    let (nodes_mem, str_mem) = tree.memory_usage();
                    let mem_str = format_size((nodes_mem + str_mem) as u64, true);
                    Line::from(vec![
                        Span::styled(" Item: ", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
                        Span::styled(name, Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
                        Span::raw(format!(
                            " | Disk: {} | Apparent: {} | Items: {} | Tree RAM: {}",
                            format_size(node.size, true),
                            format_size(node.apparent_size, true),
                            format_count(node.items),
                            mem_str
                        )),
                    ])
                } else {
                    Line::from("")
                }
            } else {
                Line::from("")
            }
        }
        None => Line::from(" Empty directory"),
    };

    let status_line = if let Some((msg, _)) = &app.status_message {
        Line::from(vec![
            Span::styled(" ● ", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
            Span::styled(msg.as_str(), Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
        ])
    } else {
        Line::from(vec![
            Span::styled(" [?]Help ", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
            Span::styled("[Enter]Open ", Style::default().fg(Color::White)),
            Span::styled("[Bksp/h]Up ", Style::default().fg(Color::White)),
            Span::styled("[d]Delete ", Style::default().fg(Color::LightRed)),
            Span::styled("[i]Info ", Style::default().fg(Color::White)),
            Span::styled("[s]Sort ", Style::default().fg(Color::White)),
            Span::styled("[a]Apparent ", Style::default().fg(Color::White)),
            Span::styled("[g]Graph ", Style::default().fg(Color::White)),
            Span::styled("[/]Filter ", Style::default().fg(Color::White)),
            Span::styled("[b]Shell ", Style::default().fg(Color::White)),
            Span::styled("[q]Quit", Style::default().fg(Color::Yellow)),
        ])
    };

    let footer_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Length(1)])
        .split(inner);

    frame.render_widget(Paragraph::new(selected_line), footer_layout[0]);
    if footer_layout.len() > 1 {
        frame.render_widget(Paragraph::new(status_line), footer_layout[1]);
    }
}

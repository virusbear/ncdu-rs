use ratatui::style::{Color, Modifier, Style};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, clap::ValueEnum)]
#[value(rename_all = "lower")]
pub enum ColorMode {
    #[default]
    Quantile,
    Classic,
}

impl ColorMode {
    pub fn toggle(&self) -> Self {
        match self {
            ColorMode::Quantile => ColorMode::Classic,
            ColorMode::Classic => ColorMode::Quantile,
        }
    }

    pub fn style_for_size(&self, size: u64, quantiles: &SizeQuantiles) -> Style {
        match self {
            ColorMode::Quantile => quantiles.style_for_size(size),
            ColorMode::Classic => classic_size_style(size),
        }
    }
}

pub fn classic_size_style(size: u64) -> Style {
    if size >= 1024 * 1024 * 1024 {
        Style::default().fg(Color::LightRed).add_modifier(Modifier::BOLD)
    } else if size >= 1024 * 1024 * 50 {
        Style::default().fg(Color::Yellow)
    } else {
        Style::default().fg(Color::Green)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SizeQuantiles {
    pub p50: u64,
    pub p95: u64,
    pub p99: u64,
}

impl SizeQuantiles {
    pub fn from_sizes(mut sizes: Vec<u64>) -> Self {
        if sizes.is_empty() {
            return Self {
                p50: 0,
                p95: 0,
                p99: 0,
            };
        }
        sizes.sort_unstable();
        let len = sizes.len();
        let p50 = sizes[(len as f64 * 0.50).min((len - 1) as f64) as usize];
        let p95 = sizes[(len as f64 * 0.95).min((len - 1) as f64) as usize];
        let p99 = sizes[(len as f64 * 0.99).min((len - 1) as f64) as usize];
        Self { p50, p95, p99 }
    }

    pub fn style_for_size(&self, size: u64) -> Style {
        if size >= self.p99 && size > 0 {
            Style::default().fg(Color::LightRed).add_modifier(Modifier::BOLD)
        } else if size > self.p50 {
            Style::default().fg(Color::Yellow)
        } else {
            Style::default().fg(Color::Green)
        }
    }
}

/// Formats bytes into human-readable string (e.g. "1.23 GiB", "456.78 MiB", "12 B")
pub fn format_size(bytes: u64, binary: bool) -> String {
    let unit_base = if binary { 1024.0 } else { 1000.0 };
    let units = if binary {
        ["B", "KiB", "MiB", "GiB", "TiB", "PiB", "EiB"]
    } else {
        ["B", "KB", "MB", "GB", "TB", "PB", "EB"]
    };

    if bytes < 1024 {
        return format!("{} {}", bytes, units[0]);
    }

    let mut size = bytes as f64;
    let mut unit_idx = 0;

    while size >= unit_base && unit_idx < units.len() - 1 {
        size /= unit_base;
        unit_idx += 1;
    }

    if size >= 100.0 {
        format!("{:.1} {}", size, units[unit_idx])
    } else {
        format!("{:.2} {}", size, units[unit_idx])
    }
}

/// Formats large integer counts with thousands separators (e.g. 1,234,567)
pub fn format_count(count: u64) -> String {
    let s = count.to_string();
    let bytes = s.as_bytes();
    let len = bytes.len();
    let mut result = String::with_capacity(len + len / 3);

    for (i, &b) in bytes.iter().enumerate() {
        if i > 0 && (len - i).is_multiple_of(3) {
            result.push(',');
        }
        result.push(b as char);
    }
    result
}

/// Generates a visual progress/percentage graph bar (e.g. "[#####.....]" or "████░░░░░░")
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GraphMode {
    Hash,
    Block,
    Both,
    None,
}

impl GraphMode {
    pub fn next(&self) -> Self {
        match self {
            GraphMode::Hash => GraphMode::Block,
            GraphMode::Block => GraphMode::Both,
            GraphMode::Both => GraphMode::None,
            GraphMode::None => GraphMode::Hash,
        }
    }
}

pub fn render_graph_bar(fraction: f64, width: usize, mode: GraphMode) -> String {
    if width == 0 || mode == GraphMode::None {
        return String::new();
    }

    let clamped = fraction.clamp(0.0, 1.0);
    let filled = (clamped * width as f64).round() as usize;
    let filled = filled.min(width);
    let empty = width - filled;

    match mode {
        GraphMode::Hash => {
            format!("[{}{}]", "#".repeat(filled), " ".repeat(empty))
        }
        GraphMode::Block => {
            format!("{}{}", "█".repeat(filled), "░".repeat(empty))
        }
        GraphMode::Both => {
            let pct = (clamped * 100.0).round() as u32;
            let bar = format!("{}{}", "█".repeat(filled), "░".repeat(empty));
            format!("{:>3}% {}", pct, bar)
        }
        GraphMode::None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_size() {
        assert_eq!(format_size(0, true), "0 B");
        assert_eq!(format_size(512, true), "512 B");
        assert_eq!(format_size(1024, true), "1.00 KiB");
        assert_eq!(format_size(1536, true), "1.50 KiB");
        assert_eq!(format_size(1024 * 1024, true), "1.00 MiB");
        assert_eq!(format_size(1024 * 1024 * 1024 * 5, true), "5.00 GiB");
    }

    #[test]
    fn test_format_count() {
        assert_eq!(format_count(0), "0");
        assert_eq!(format_count(999), "999");
        assert_eq!(format_count(1000), "1,000");
        assert_eq!(format_count(1234567), "1,234,567");
    }

    #[test]
    fn test_render_graph_bar() {
        assert_eq!(render_graph_bar(0.5, 10, GraphMode::Hash), "[#####     ]");
        assert_eq!(render_graph_bar(1.0, 4, GraphMode::Block), "████");
    }

    #[test]
    fn test_size_quantiles_empty() {
        let q = SizeQuantiles::from_sizes(vec![]);
        assert_eq!(q, SizeQuantiles { p50: 0, p95: 0, p99: 0 });
        assert_eq!(q.style_for_size(0), Style::default().fg(Color::Green));
    }

    #[test]
    fn test_size_quantiles_single_item() {
        let q = SizeQuantiles::from_sizes(vec![500]);
        assert_eq!(q, SizeQuantiles { p50: 500, p95: 500, p99: 500 });
        assert_eq!(
            q.style_for_size(500),
            Style::default().fg(Color::LightRed).add_modifier(Modifier::BOLD)
        );
        assert_eq!(q.style_for_size(0), Style::default().fg(Color::Green));
    }

    #[test]
    fn test_size_quantiles_uniform() {
        let q = SizeQuantiles::from_sizes(vec![1000; 100]);
        assert_eq!(q, SizeQuantiles { p50: 1000, p95: 1000, p99: 1000 });
        assert_eq!(
            q.style_for_size(1000),
            Style::default().fg(Color::LightRed).add_modifier(Modifier::BOLD)
        );
    }

    #[test]
    fn test_size_quantiles_distribution() {
        // 100 items: 0..=99
        let sizes: Vec<u64> = (1..=100).collect();
        let q = SizeQuantiles::from_sizes(sizes);
        // p50 is index 50 -> 51
        // p95 is index 95 -> 96
        // p99 is index 99 -> 100
        assert_eq!(q.p50, 51);
        assert_eq!(q.p95, 96);
        assert_eq!(q.p99, 100);

        // <= p50 -> Green
        assert_eq!(q.style_for_size(10), Style::default().fg(Color::Green));
        assert_eq!(q.style_for_size(51), Style::default().fg(Color::Green));

        // > p50 and < p99 -> Yellow
        assert_eq!(q.style_for_size(52), Style::default().fg(Color::Yellow));
        assert_eq!(q.style_for_size(99), Style::default().fg(Color::Yellow));

        // >= p99 -> LightRed + BOLD
        assert_eq!(
            q.style_for_size(100),
            Style::default().fg(Color::LightRed).add_modifier(Modifier::BOLD)
        );
        assert_eq!(
            q.style_for_size(200),
            Style::default().fg(Color::LightRed).add_modifier(Modifier::BOLD)
        );
    }

    #[test]
    fn test_color_mode_toggle_and_style() {
        let mode = ColorMode::Quantile;
        assert_eq!(mode.toggle(), ColorMode::Classic);
        assert_eq!(mode.toggle().toggle(), ColorMode::Quantile);

        let q = SizeQuantiles::from_sizes(vec![10, 20, 30, 40, 100]);
        // p50 is 30, p95 is 100, p99 is 100
        // Quantile mode with 30 (<= p50)
        assert_eq!(
            ColorMode::Quantile.style_for_size(30, &q),
            Style::default().fg(Color::Green)
        );
        // Quantile mode with 40 (> p50, < p99)
        assert_eq!(
            ColorMode::Quantile.style_for_size(40, &q),
            Style::default().fg(Color::Yellow)
        );
        // Quantile mode with 100 (>= p99)
        assert_eq!(
            ColorMode::Quantile.style_for_size(100, &q),
            Style::default().fg(Color::LightRed).add_modifier(Modifier::BOLD)
        );

        // Classic mode with 30 bytes (< 50 MiB)
        assert_eq!(
            ColorMode::Classic.style_for_size(30, &q),
            Style::default().fg(Color::Green)
        );
        // Classic mode with >= 1 GiB
        assert_eq!(
            ColorMode::Classic.style_for_size(1024 * 1024 * 1024, &q),
            Style::default().fg(Color::LightRed).add_modifier(Modifier::BOLD)
        );
        // Classic mode with >= 50 MiB
        assert_eq!(
            ColorMode::Classic.style_for_size(50 * 1024 * 1024, &q),
            Style::default().fg(Color::Yellow)
        );
    }
}

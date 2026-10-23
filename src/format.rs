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
    } else if size >= 10.0 {
        format!("{:.2} {}", size, units[unit_idx])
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
        if i > 0 && (len - i) % 3 == 0 {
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
}

# ncdu-rs

A fast, memory-efficient NCurses-like disk usage analyzer written in Rust with [Ratatui](https://github.com/ratatui/ratatui).

## Key Features

- **Ultra-Low Memory Footprint**: Uses an arena-based filesystem tree with contiguous string pooling and sibling-indexed nodes (only 40 bytes per filesystem entry).
- **Blazing Fast Concurrent Scanning**: Multi-threaded parallel directory crawler with configurable worker thread pool.
- **Accurate Disk Usage & Inode Deduplication**: Accurately accounts for hardlinks on POSIX filesystems without double-counting disk blocks.
- **Interactive Ratatui TUI**:
  - Visual relative percentage bars (`[#####.....]`, block bars, percentages)
  - Multi-column sorting (Disk usage, Apparent size, Item count, Name, Ascending / Descending)
  - Real-time search and regex filtering
  - File / Directory deletion with confirmation dialog
  - Item details inspection & in-memory diagnostic modal
  - Interactive subshell spawning in the current directory (`b`)
  - Live animated scanning progress view with rate counters

## Keybindings

| Key | Action |
| --- | --- |
| `↑` / `k` | Move cursor up |
| `↓` / `j` | Move cursor down |
| `Enter` / `→` / `l` | Enter directory |
| `Backspace` / `←` / `h` | Go up to parent directory |
| `Home` / `g` | Jump to first item |
| `End` / `G` | Jump to last item |
| `PageUp` / `PageDown` | Scroll full page |
| `d` | Delete selected file or directory (with confirmation) |
| `i` | Show item details & tree memory diagnostics |
| `s` | Cycle sort criterion (Disk Size → Name → Items → Apparent Size) |
| `S` | Toggle sort order (Ascending / Descending) |
| `a` | Toggle between apparent size and allocated disk usage |
| `g` / `c` | Cycle graph bar visual styles |
| `/` / `f` | Filter items by substring or regex |
| `r` | Rescan current directory from disk |
| `b` | Spawn subshell (`$SHELL`) in current directory |
| `?` / `F1` | Show / hide help modal |
| `q` / `Esc` | Quit / Close modal |

## CLI Options

```
ncdu-rs [OPTIONS] [PATH]

Arguments:
  [PATH]  Directory to scan (defaults to current working directory) [default: .]

Options:
  -x, --one-file-system    Do not cross filesystem boundaries
  -a, --apparent-size      Display apparent sizes by default instead of disk usage
  -t, --threads <THREADS>  Number of scanner worker threads
  -h, --help               Print help
  -V, --version            Print version
```

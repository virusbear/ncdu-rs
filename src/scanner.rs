use crate::format::ColorMode;
use crate::tree::{FsTree, NodeFlags, NodeId};
use crossbeam_channel::{Receiver, unbounded};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Instant;

#[cfg(unix)]
use std::os::unix::fs::MetadataExt;

#[derive(Debug, Clone)]
pub struct ScanOptions {
    pub same_filesystem: bool,
    pub apparent_size_default: bool,
    pub color_mode: ColorMode,
    pub num_threads: usize,
}

impl Default for ScanOptions {
    fn default() -> Self {
        Self {
            same_filesystem: false,
            apparent_size_default: false,
            color_mode: ColorMode::default(),
            num_threads: num_cpus::get().clamp(2, 16),
        }
    }
}

pub struct ScanStats {
    pub files_count: AtomicU64,
    pub dirs_count: AtomicU64,
    pub total_size: AtomicU64,
    pub total_apparent: AtomicU64,
    pub errors_count: AtomicU64,
    pub current_path: parking_lot::RwLock<String>,
    pub is_done: AtomicBool,
    pub is_canceled: AtomicBool,
    pub start_time: Instant,
}

impl Default for ScanStats {
    fn default() -> Self {
        Self {
            files_count: AtomicU64::new(0),
            dirs_count: AtomicU64::new(1),
            total_size: AtomicU64::new(0),
            total_apparent: AtomicU64::new(0),
            errors_count: AtomicU64::new(0),
            current_path: parking_lot::RwLock::new(String::new()),
            is_done: AtomicBool::new(false),
            is_canceled: AtomicBool::new(false),
            start_time: Instant::now(),
        }
    }
}

impl ScanStats {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_current_path(&self, path: &str) {
        let mut guard = self.current_path.write();
        guard.clear();
        guard.push_str(path);
    }

    pub fn get_current_path(&self) -> String {
        self.current_path.read().clone()
    }
}

#[derive(Debug)]
struct ScannedEntry {
    name: String,
    path: PathBuf,
    flags: NodeFlags,
    size: u64,
    apparent_size: u64,
    dev: u64,
    ino: u64,
    nlink: u64,
    is_dir: bool,
}

enum ScanMessage {
    DirectoryResults {
        parent_id: NodeId,
        entries: Vec<ScannedEntry>,
    },
    DirectoryError {
        parent_id: NodeId,
    },
}

struct WorkItem {
    node_id: NodeId,
    path: PathBuf,
}

pub struct ScannerHandle {
    pub stats: Arc<ScanStats>,
    pub cancel_flag: Arc<AtomicBool>,
    tree_receiver: Receiver<FsTree>,
}

impl ScannerHandle {
    pub fn try_recv_tree(&self) -> Option<FsTree> {
        self.tree_receiver.try_recv().ok()
    }

    #[allow(dead_code)]
    pub fn wait_tree(self) -> Option<FsTree> {
        self.tree_receiver.recv().ok()
    }

    pub fn cancel(&self) {
        self.cancel_flag.store(true, Ordering::SeqCst);
        self.stats.is_canceled.store(true, Ordering::SeqCst);
    }
}

pub fn start_scan(root_path: PathBuf, options: ScanOptions) -> ScannerHandle {
    let stats = Arc::new(ScanStats::new());
    let cancel_flag = Arc::new(AtomicBool::new(false));
    let (tree_tx, tree_rx) = unbounded();

    let stats_clone = Arc::clone(&stats);
    let cancel_clone = Arc::clone(&cancel_flag);

    thread::spawn(move || {
        let tree = run_scanner(root_path, options, stats_clone, cancel_clone);
        let _ = tree_tx.send(tree);
    });

    ScannerHandle {
        stats,
        cancel_flag,
        tree_receiver: tree_rx,
    }
}

fn run_scanner(
    root_path: PathBuf,
    options: ScanOptions,
    stats: Arc<ScanStats>,
    cancel_flag: Arc<AtomicBool>,
) -> FsTree {
    let mut tree = FsTree::new(&root_path);

    let root_dev = get_device_id(&root_path);

    let (work_tx, work_rx) = unbounded::<WorkItem>();
    let (result_tx, result_rx) = unbounded::<ScanMessage>();

    let pending_dirs = Arc::new(AtomicU64::new(1));

    // Send initial root dir work item
    let _ = work_tx.send(WorkItem {
        node_id: NodeId::ROOT,
        path: root_path.clone(),
    });

    // Spawn worker threads
    let num_workers = options.num_threads;
    for _ in 0..num_workers {
        let work_rx_c = work_rx.clone();
        let result_tx_c = result_tx.clone();
        let cancel_c = Arc::clone(&cancel_flag);
        let stats_c = Arc::clone(&stats);
        let same_fs = options.same_filesystem;

        thread::spawn(move || {
            while let Ok(work) = work_rx_c.recv() {
                if cancel_c.load(Ordering::Relaxed) {
                    break;
                }

                stats_c.set_current_path(&work.path.to_string_lossy());

                match std::fs::read_dir(&work.path) {
                    Ok(read_dir) => {
                        let mut entries = Vec::new();
                        for entry_res in read_dir {
                            if cancel_c.load(Ordering::Relaxed) {
                                break;
                            }
                            match entry_res {
                                Ok(entry) => {
                                    let path = entry.path();
                                    let file_name = entry.file_name().to_string_lossy().to_string();

                                    let meta_res = std::fs::symlink_metadata(&path);
                                    match meta_res {
                                        Ok(meta) => {
                                            let is_symlink = meta.file_type().is_symlink();
                                            let is_dir = meta.is_dir();

                                            #[cfg(unix)]
                                            let (size, apparent_size, dev, ino, nlink) = {
                                                let apparent = meta.len();
                                                let disk = meta.blocks() * 512;
                                                (disk, apparent, meta.dev(), meta.ino(), meta.nlink())
                                            };

                                            #[cfg(not(unix))]
                                            let (size, apparent_size, dev, ino, nlink) = {
                                                let len = meta.len();
                                                (len, len, 0, 0, 1)
                                            };

                                            let mut flags = NodeFlags::empty();
                                            if is_dir {
                                                flags |= NodeFlags::IS_DIR;
                                            }
                                            if is_symlink {
                                                flags |= NodeFlags::IS_SYMLINK;
                                            }

                                            // Check same filesystem boundary
                                            if is_dir && same_fs && root_dev != 0 && dev != root_dev {
                                                flags |= NodeFlags::IS_EXCLUDED;
                                            }

                                            entries.push(ScannedEntry {
                                                name: file_name,
                                                path,
                                                flags,
                                                size,
                                                apparent_size,
                                                dev,
                                                ino,
                                                nlink,
                                                is_dir,
                                            });
                                        }
                                        Err(_) => {
                                            stats_c.errors_count.fetch_add(1, Ordering::Relaxed);
                                            entries.push(ScannedEntry {
                                                name: file_name,
                                                path,
                                                flags: NodeFlags::IS_ERROR,
                                                size: 0,
                                                apparent_size: 0,
                                                dev: 0,
                                                ino: 0,
                                                nlink: 1,
                                                is_dir: false,
                                            });
                                        }
                                    }
                                }
                                Err(_) => {
                                    stats_c.errors_count.fetch_add(1, Ordering::Relaxed);
                                }
                            }
                        }

                        let _ = result_tx_c.send(ScanMessage::DirectoryResults {
                            parent_id: work.node_id,
                            entries,
                        });
                    }
                    Err(_) => {
                        stats_c.errors_count.fetch_add(1, Ordering::Relaxed);
                        let _ = result_tx_c.send(ScanMessage::DirectoryError {
                            parent_id: work.node_id,
                        });
                    }
                }
            }
        });
    }

    // Hardlink tracking set: (dev, ino)
    let mut seen_hardlinks: HashSet<(u64, u64)> = HashSet::new();

    // Aggregator loop
    while let Ok(msg) = result_rx.recv() {
        if cancel_flag.load(Ordering::Relaxed) {
            break;
        }

        match msg {
            ScanMessage::DirectoryResults { parent_id, entries } => {
                let mut dir_added_size: u64 = 0;
                let mut dir_added_apparent: u64 = 0;
                let mut dir_added_items: u64 = 0;

                for entry in entries {
                    let mut flags = entry.flags;
                    let mut size = entry.size;
                    let apparent_size = entry.apparent_size;

                    // Deduplicate hardlinks with multiple links
                    if entry.nlink > 1
                        && !entry.is_dir
                        && entry.dev != 0
                        && entry.ino != 0
                        && !seen_hardlinks.insert((entry.dev, entry.ino))
                    {
                        // Already counted this inode elsewhere on same device
                        flags |= NodeFlags::IS_HARDLINK_SHARED;
                        size = 0; // Don't double count disk allocation
                    }

                    let child_id = tree.add_child(
                        parent_id,
                        &entry.name,
                        flags,
                        size,
                        apparent_size,
                        1,
                    );

                    if entry.is_dir && !flags.contains(NodeFlags::IS_EXCLUDED) && !flags.contains(NodeFlags::IS_SYMLINK) {
                        pending_dirs.fetch_add(1, Ordering::SeqCst);
                        stats.dirs_count.fetch_add(1, Ordering::Relaxed);
                        let _ = work_tx.send(WorkItem {
                            node_id: child_id,
                            path: entry.path,
                        });
                    } else {
                        stats.files_count.fetch_add(1, Ordering::Relaxed);
                    }

                    dir_added_size = dir_added_size.saturating_add(size);
                    dir_added_apparent = dir_added_apparent.saturating_add(apparent_size);
                    dir_added_items = dir_added_items.saturating_add(1);
                }

                tree.add_to_ancestors(
                    parent_id.0,
                    dir_added_size,
                    dir_added_apparent,
                    dir_added_items,
                );

                stats.total_size.fetch_add(dir_added_size, Ordering::Relaxed);
                stats.total_apparent.fetch_add(dir_added_apparent, Ordering::Relaxed);

                let rem = pending_dirs.fetch_sub(1, Ordering::SeqCst);
                if rem == 1 {
                    // All pending directories have been scanned
                    break;
                }
            }
            ScanMessage::DirectoryError { parent_id } => {
                if let Some(node) = tree.get_node_mut(parent_id) {
                    node.flags |= NodeFlags::IS_ERROR;
                }
                let rem = pending_dirs.fetch_sub(1, Ordering::SeqCst);
                if rem == 1 {
                    break;
                }
            }
        }
    }

    // Drop tracking set to free memory immediately
    drop(seen_hardlinks);

    tree.shrink_to_fit();

    stats.is_done.store(true, Ordering::SeqCst);
    tree
}

fn get_device_id(path: &Path) -> u64 {
    #[cfg(unix)]
    {
        if let Ok(meta) = std::fs::metadata(path) {
            return meta.dev();
        }
    }
    let _ = path;
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_scanner_on_cargo_toml() {
        let temp_dir = std::env::temp_dir().join("ncdu_rs_test_scan");
        let _ = std::fs::remove_dir_all(&temp_dir);
        std::fs::create_dir_all(temp_dir.join("sub")).unwrap();
        std::fs::write(temp_dir.join("a.txt"), "hello").unwrap();
        std::fs::write(temp_dir.join("sub").join("b.txt"), "world!!!").unwrap();

        let handle = start_scan(temp_dir.clone(), ScanOptions::default());
        let tree = handle.wait_tree().unwrap();

        assert!(tree.nodes.len() >= 3);
        let root = tree.get_node(NodeId::ROOT).unwrap();
        assert!(root.items >= 3);
        assert!(root.apparent_size >= 13);

        let _ = std::fs::remove_dir_all(&temp_dir);
    }
}

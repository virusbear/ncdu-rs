use crate::format::{ColorMode, GraphMode};
use crate::scanner::{ScanOptions, ScanStats, ScannerHandle, start_scan};
use crate::tree::{FsTree, NodeId};
use regex::Regex;
use std::cmp::Ordering as CmpOrdering;
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirEntry {
    Parent,
    Node(NodeId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortBy {
    Size,
    Name,
    Items,
    ApparentSize,
}

impl SortBy {
    pub fn next(&self) -> Self {
        match self {
            SortBy::Size => SortBy::Name,
            SortBy::Name => SortBy::Items,
            SortBy::Items => SortBy::ApparentSize,
            SortBy::ApparentSize => SortBy::Size,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            SortBy::Size => "Disk Usage",
            SortBy::Name => "Name",
            SortBy::Items => "Item Count",
            SortBy::ApparentSize => "Apparent Size",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortOrder {
    Ascending,
    Descending,
}

impl SortOrder {
    pub fn toggle(&self) -> Self {
        match self {
            SortOrder::Ascending => SortOrder::Descending,
            SortOrder::Descending => SortOrder::Ascending,
        }
    }

    pub fn symbol(&self) -> &'static str {
        match self {
            SortOrder::Ascending => "▲",
            SortOrder::Descending => "▼",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModalState {
    None,
    Help,
    Info(NodeId),
    DeleteConfirm {
        target_id: NodeId,
        is_dir: bool,
        name: String,
        path: PathBuf,
        is_deleting: bool,
    },
    FilterPrompt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppMode {
    Scanning,
    Browsing,
    Quitting,
}

pub struct App {
    pub mode: AppMode,
    pub tree: Option<FsTree>,
    pub scanner_handle: Option<ScannerHandle>,
    pub scan_stats: Option<Arc<ScanStats>>,

    pub current_dir: NodeId,
    pub selected_index: usize,
    pub dir_history: Vec<(NodeId, usize)>, // (dir_id, selected_index)

    pub sort_by: SortBy,
    pub sort_order: SortOrder,
    pub apparent_size_mode: bool,
    pub graph_mode: GraphMode,
    pub color_mode: ColorMode,

    pub filter_text: String,
    pub active_items: Vec<DirEntry>,

    pub modal: ModalState,
    pub status_message: Option<(String, std::time::Instant)>,
    pub root_path: PathBuf,
    pub scan_options: ScanOptions,
}

impl App {
    pub fn new(root_path: PathBuf, scan_options: ScanOptions) -> Self {
        let apparent = scan_options.apparent_size_default;
        let color_mode = scan_options.color_mode;
        let mut app = Self {
            mode: AppMode::Scanning,
            tree: None,
            scanner_handle: None,
            scan_stats: None,
            current_dir: NodeId::ROOT,
            selected_index: 0,
            dir_history: Vec::new(),
            sort_by: if apparent { SortBy::ApparentSize } else { SortBy::Size },
            sort_order: SortOrder::Descending,
            apparent_size_mode: apparent,
            graph_mode: GraphMode::Hash,
            color_mode,
            filter_text: String::new(),
            active_items: Vec::new(),
            modal: ModalState::None,
            status_message: None,
            root_path: root_path.clone(),
            scan_options: scan_options.clone(),
        };

        app.start_scanner();
        app
    }

    pub fn start_scanner(&mut self) {
        let handle = start_scan(self.root_path.clone(), self.scan_options.clone());
        self.scan_stats = Some(Arc::clone(&handle.stats));
        self.scanner_handle = Some(handle);
        self.mode = AppMode::Scanning;
    }

    pub fn tick(&mut self) {
        if self.mode == AppMode::Scanning
            && let Some(handle) = &self.scanner_handle
            && let Some(tree) = handle.try_recv_tree()
        {
            self.tree = Some(tree);
            self.mode = AppMode::Browsing;
            self.scanner_handle = None;
            self.current_dir = NodeId::ROOT;
            self.selected_index = 0;
            self.update_active_items();
        }

        // Clear expired status messages after 4 seconds
        if let Some((_, timestamp)) = self.status_message
            && timestamp.elapsed().as_secs() >= 4
        {
            self.status_message = None;
        }
    }

    pub fn set_status(&mut self, msg: impl Into<String>) {
        self.status_message = Some((msg.into(), std::time::Instant::now()));
    }

    pub fn update_active_items(&mut self) {
        let Some(tree) = &self.tree else {
            self.active_items.clear();
            return;
        };

        let mut children = tree.get_children(self.current_dir);

        // Apply filter if active
        if !self.filter_text.trim().is_empty() {
            let filter_query = self.filter_text.trim();
            if let Ok(regex) = Regex::new(&format!("(?i){}", filter_query)) {
                children.retain(|&id| {
                    let name = tree.get_name(id);
                    regex.is_match(name)
                });
            } else {
                let lower_query = filter_query.to_lowercase();
                children.retain(|&id| {
                    let name = tree.get_name(id).to_lowercase();
                    name.contains(&lower_query)
                });
            }
        }

        // Sort items
        let sort_by = self.sort_by;
        let sort_order = self.sort_order;
        let apparent = self.apparent_size_mode;

        children.sort_by(|&a, &b| {
            let node_a = tree.get_node(a).unwrap();
            let node_b = tree.get_node(b).unwrap();

            // Directories first or by sort criteria
            let cmp = match sort_by {
                SortBy::Size => {
                    let sz_a = if apparent { node_a.apparent_size } else { node_a.size };
                    let sz_b = if apparent { node_b.apparent_size } else { node_b.size };
                    sz_a.cmp(&sz_b)
                }
                SortBy::ApparentSize => node_a.apparent_size.cmp(&node_b.apparent_size),
                SortBy::Items => node_a.items.cmp(&node_b.items),
                SortBy::Name => {
                    let name_a = tree.get_name(a);
                    let name_b = tree.get_name(b);
                    name_a.to_lowercase().cmp(&name_b.to_lowercase())
                }
            };

            let ord = match sort_order {
                SortOrder::Ascending => cmp,
                SortOrder::Descending => cmp.reverse(),
            };

            if ord == CmpOrdering::Equal {
                // Secondary sort by name
                let name_a = tree.get_name(a);
                let name_b = tree.get_name(b);
                name_a.cmp(name_b)
            } else {
                ord
            }
        });

        let is_root = self.current_dir == NodeId::ROOT
            || tree
                .get_node(self.current_dir)
                .is_none_or(|n| n.parent == crate::tree::INVALID_INDEX);

        if is_root {
            self.active_items = children.into_iter().map(DirEntry::Node).collect();
        } else {
            self.active_items = std::iter::once(DirEntry::Parent)
                .chain(children.into_iter().map(DirEntry::Node))
                .collect();
        }

        if self.active_items.is_empty() {
            self.selected_index = 0;
        } else if self.selected_index >= self.active_items.len() {
            self.selected_index = self.active_items.len() - 1;
        }
    }

    pub fn selected_entry(&self) -> Option<DirEntry> {
        self.active_items.get(self.selected_index).copied()
    }

    pub fn selected_node(&self) -> Option<NodeId> {
        match self.selected_entry() {
            Some(DirEntry::Node(id)) => Some(id),
            _ => None,
        }
    }

    pub fn move_up(&mut self) {
        if self.selected_index > 0 {
            self.selected_index -= 1;
        }
    }

    pub fn move_down(&mut self) {
        if !self.active_items.is_empty() && self.selected_index + 1 < self.active_items.len() {
            self.selected_index += 1;
        }
    }

    pub fn page_up(&mut self, page_size: usize) {
        self.selected_index = self.selected_index.saturating_sub(page_size);
    }

    pub fn page_down(&mut self, page_size: usize) {
        if !self.active_items.is_empty() {
            self.selected_index = (self.selected_index + page_size).min(self.active_items.len() - 1);
        }
    }

    pub fn move_home(&mut self) {
        self.selected_index = 0;
    }

    pub fn move_end(&mut self) {
        if !self.active_items.is_empty() {
            self.selected_index = self.active_items.len() - 1;
        }
    }

    pub fn enter_directory(&mut self) {
        match self.selected_entry() {
            Some(DirEntry::Parent) => {
                self.leave_directory();
            }
            Some(DirEntry::Node(selected_id)) => {
                let Some(tree) = &self.tree else { return };
                let Some(node) = tree.get_node(selected_id) else {
                    return;
                };

                if node.is_dir() {
                    self.dir_history.push((self.current_dir, self.selected_index));
                    self.current_dir = selected_id;
                    self.selected_index = 0;
                    self.filter_text.clear();
                    self.update_active_items();
                }
            }
            None => {}
        }
    }

    pub fn leave_directory(&mut self) {
        let Some(tree) = &self.tree else { return };

        if let Some((prev_dir, prev_idx)) = self.dir_history.pop() {
            self.current_dir = prev_dir;
            self.selected_index = prev_idx;
            self.filter_text.clear();
            self.update_active_items();
        } else {
            // Check if current_dir has a parent in tree
            if let Some(curr_node) = tree.get_node(self.current_dir)
                && curr_node.parent != crate::tree::INVALID_INDEX
            {
                self.current_dir = NodeId(curr_node.parent);
                self.selected_index = 0;
                self.filter_text.clear();
                self.update_active_items();
            }
        }
    }

    pub fn cycle_sort(&mut self) {
        self.sort_by = self.sort_by.next();
        self.update_active_items();
        self.set_status(format!("Sort by: {}", self.sort_by.label()));
    }

    pub fn toggle_sort_order(&mut self) {
        self.sort_order = self.sort_order.toggle();
        self.update_active_items();
        self.set_status(format!("Sort order: {:?}", self.sort_order));
    }

    pub fn toggle_apparent_size(&mut self) {
        self.apparent_size_mode = !self.apparent_size_mode;
        self.update_active_items();
        if self.apparent_size_mode {
            self.set_status("Displaying: Apparent Size");
        } else {
            self.set_status("Displaying: Disk Usage");
        }
    }

    pub fn toggle_color_mode(&mut self) {
        self.color_mode = self.color_mode.toggle();
        match self.color_mode {
            ColorMode::Quantile => {
                self.set_status("Color mode: Quantile (P50/P95/P99)");
            }
            ColorMode::Classic => {
                self.set_status("Color mode: Classic (Fixed thresholds)");
            }
        }
    }

    pub fn cycle_graph_mode(&mut self) {
        self.graph_mode = self.graph_mode.next();
        self.set_status(format!("Graph mode: {:?}", self.graph_mode));
    }

    pub fn show_info(&mut self) {
        if let Some(id) = self.selected_node() {
            self.modal = ModalState::Info(id);
        }
    }

    pub fn show_help(&mut self) {
        self.modal = ModalState::Help;
    }

    pub fn prompt_filter(&mut self) {
        self.modal = ModalState::FilterPrompt;
    }

    pub fn prompt_delete(&mut self) {
        let Some(id) = self.selected_node() else { return };
        let Some(tree) = &self.tree else { return };
        let Some(node) = tree.get_node(id) else { return };

        let name = tree.get_name(id).to_string();
        let path = tree.get_full_path(id);

        self.modal = ModalState::DeleteConfirm {
            target_id: id,
            is_dir: node.is_dir(),
            name,
            path,
            is_deleting: false,
        };
    }

    pub fn confirm_delete(&mut self) {
        let (target_id, path, is_dir) = match &self.modal {
            ModalState::DeleteConfirm {
                target_id,
                path,
                is_dir,
                ..
            } => (*target_id, path.clone(), *is_dir),
            _ => return,
        };

        // Perform actual disk deletion
        let res = if is_dir {
            std::fs::remove_dir_all(&path)
        } else {
            std::fs::remove_file(&path)
        };

        match res {
            Ok(_) => {
                if let Some(tree) = &mut self.tree {
                    tree.delete_node(target_id);
                }
                self.update_active_items();
                self.modal = ModalState::None;
                self.set_status(format!("Successfully deleted {}", path.display()));
            }
            Err(e) => {
                self.modal = ModalState::None;
                self.set_status(format!("Failed to delete: {}", e));
            }
        }
    }

    pub fn close_modal(&mut self) {
        self.modal = ModalState::None;
    }

    pub fn rescan(&mut self) {
        self.tree = None;
        self.dir_history.clear();
        self.active_items.clear();
        self.selected_index = 0;
        self.filter_text.clear();
        self.modal = ModalState::None;
        self.start_scanner();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::NodeFlags;

    #[test]
    fn test_sorting_and_filtering() {
        let mut app = App::new(PathBuf::from("/tmp"), ScanOptions::default());
        let mut tree = FsTree::new("/tmp");

        let c1 = tree.add_child(NodeId::ROOT, "zeta.txt", NodeFlags::empty(), 100, 100, 1);
        let c2 = tree.add_child(NodeId::ROOT, "alpha.txt", NodeFlags::empty(), 500, 500, 1);
        let c3 = tree.add_child(NodeId::ROOT, "beta.dir", NodeFlags::IS_DIR, 300, 300, 5);

        app.tree = Some(tree);
        app.mode = AppMode::Browsing;

        // Default Sort by Size Descending: alpha (500), beta (300), zeta (100)
        app.update_active_items();
        assert_eq!(app.active_items.len(), 3);
        assert_eq!(app.active_items[0], DirEntry::Node(c2));
        assert_eq!(app.active_items[1], DirEntry::Node(c3));
        assert_eq!(app.active_items[2], DirEntry::Node(c1));

        // Sort by Name Ascending: alpha, beta, zeta
        app.sort_by = SortBy::Name;
        app.sort_order = SortOrder::Ascending;
        app.update_active_items();
        assert_eq!(app.active_items[0], DirEntry::Node(c2));
        assert_eq!(app.active_items[1], DirEntry::Node(c3));
        assert_eq!(app.active_items[2], DirEntry::Node(c1));

        // Filter for "eta" -> should match "zeta.txt" and "beta.dir"
        app.filter_text = "eta".to_string();
        app.update_active_items();
        assert_eq!(app.active_items.len(), 2);

        // Filter regex: "^z.*" -> should match only "zeta.txt"
        app.filter_text = "^z.*".to_string();
        app.update_active_items();
        assert_eq!(app.active_items.len(), 1);
        assert_eq!(app.active_items[0], DirEntry::Node(c1));
    }

    #[test]
    fn test_navigation_and_modals() {
        let mut app = App::new(PathBuf::from("/tmp"), ScanOptions::default());
        let mut tree = FsTree::new("/tmp");

        let dir1 = tree.add_child(NodeId::ROOT, "subdir", NodeFlags::IS_DIR, 1000, 1000, 2);
        let f1 = tree.add_child(dir1, "subfile.txt", NodeFlags::empty(), 500, 500, 1);

        app.tree = Some(tree);
        app.mode = AppMode::Browsing;
        app.update_active_items();

        // In root directory, no .. parent entry
        assert_eq!(app.current_dir, NodeId::ROOT);
        assert_eq!(app.active_items.len(), 1);
        assert_eq!(app.active_items[0], DirEntry::Node(dir1));
        assert_eq!(app.selected_node(), Some(dir1));

        // Enter directory
        app.enter_directory();
        assert_eq!(app.current_dir, dir1);
        assert_eq!(app.dir_history.len(), 1);

        // In subdirectory, first item is .. (Parent)
        assert_eq!(app.active_items.len(), 2);
        assert_eq!(app.active_items[0], DirEntry::Parent);
        assert_eq!(app.active_items[1], DirEntry::Node(f1));
        assert_eq!(app.selected_entry(), Some(DirEntry::Parent));
        assert_eq!(app.selected_node(), None);

        // Enter directory while on .. navigates back up
        app.enter_directory();
        assert_eq!(app.current_dir, NodeId::ROOT);
        assert_eq!(app.dir_history.len(), 0);

        // Enter directory again to test leave_directory
        app.enter_directory();
        assert_eq!(app.current_dir, dir1);
        app.leave_directory();
        assert_eq!(app.current_dir, NodeId::ROOT);
        assert_eq!(app.dir_history.len(), 0);

        // Test modal transitions
        app.show_help();
        assert_eq!(app.modal, ModalState::Help);
        app.close_modal();
        assert_eq!(app.modal, ModalState::None);

        app.show_info();
        assert_eq!(app.modal, ModalState::Info(dir1));
        app.close_modal();
        assert_eq!(app.modal, ModalState::None);
    }

    #[test]
    fn test_color_mode_toggle() {
        let mut app = App::new(PathBuf::from("/tmp"), ScanOptions::default());
        assert_eq!(app.color_mode, ColorMode::Quantile);

        app.toggle_color_mode();
        assert_eq!(app.color_mode, ColorMode::Classic);
        assert!(
            app.status_message
                .as_ref()
                .unwrap()
                .0
                .contains("Classic")
        );

        app.toggle_color_mode();
        assert_eq!(app.color_mode, ColorMode::Quantile);
        assert!(
            app.status_message
                .as_ref()
                .unwrap()
                .0
                .contains("Quantile")
        );
    }
}

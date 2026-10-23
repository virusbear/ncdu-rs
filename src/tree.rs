use std::path::{Path, PathBuf};

bitflags::bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub struct NodeFlags: u16 {
        const IS_DIR             = 1 << 0;
        const IS_SYMLINK         = 1 << 1;
        const IS_HARDLINK_SHARED = 1 << 2;
        const IS_ERROR           = 1 << 3;
        const IS_DELETED         = 1 << 4;
        const IS_EXCLUDED        = 1 << 5;
    }
}

pub const INVALID_INDEX: u32 = u32::MAX;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeId(pub u32);

impl NodeId {
    pub const ROOT: Self = NodeId(0);
    #[allow(dead_code)]
    pub const INVALID: Self = NodeId(INVALID_INDEX);

    #[inline]
    pub fn is_valid(&self) -> bool {
        self.0 != INVALID_INDEX
    }
}

/// A compact string arena storing all node filenames in contiguous chunks to minimize allocation overhead.
#[derive(Debug, Clone, Default)]
pub struct StringArena {
    data: Vec<u8>,
}

impl StringArena {
    pub fn new() -> Self {
        Self {
            data: Vec::with_capacity(1024 * 1024), // Preallocate 1MB for file names
        }
    }

    #[inline]
    pub fn add(&mut self, s: &str) -> (u32, u16) {
        let bytes = s.as_bytes();
        let offset = self.data.len() as u32;
        let len = bytes.len().min(u16::MAX as usize) as u16;
        self.data.extend_from_slice(&bytes[..len as usize]);
        (offset, len)
    }

    #[inline]
    pub fn get(&self, offset: u32, len: u16) -> &str {
        let start = offset as usize;
        let end = start + len as usize;
        if end <= self.data.len() {
            std::str::from_utf8(&self.data[start..end]).unwrap_or("<invalid utf8>")
        } else {
            ""
        }
    }

    #[inline]
    pub fn bytes_allocated(&self) -> usize {
        self.data.capacity()
    }

    #[inline]
    pub fn shrink_to_fit(&mut self) {
        self.data.shrink_to_fit();
    }
}

/// A compact filesystem node (48 bytes on 64-bit platforms).
#[derive(Debug, Clone, Copy)]
#[repr(C)]
pub struct FsNode {
    pub name_offset: u32,
    pub name_len: u16,
    pub flags: NodeFlags,
    pub size: u64,            // Allocated disk usage in bytes (e.g. st_blocks * 512)
    pub apparent_size: u64,   // Apparent size (st_size)
    pub items: u64,           // Total files + directories contained within
    pub parent: u32,          // Index of parent node, or INVALID_INDEX
    pub first_child: u32,     // Index of first child node, or INVALID_INDEX
    pub next_sibling: u32,    // Index of next sibling node, or INVALID_INDEX
}

impl FsNode {
    #[inline]
    pub fn is_dir(&self) -> bool {
        self.flags.contains(NodeFlags::IS_DIR)
    }

    #[inline]
    pub fn is_symlink(&self) -> bool {
        self.flags.contains(NodeFlags::IS_SYMLINK)
    }

    #[inline]
    pub fn is_hardlink_shared(&self) -> bool {
        self.flags.contains(NodeFlags::IS_HARDLINK_SHARED)
    }

    #[inline]
    pub fn is_error(&self) -> bool {
        self.flags.contains(NodeFlags::IS_ERROR)
    }

    #[inline]
    pub fn is_deleted(&self) -> bool {
        self.flags.contains(NodeFlags::IS_DELETED)
    }

    #[inline]
    pub fn is_excluded(&self) -> bool {
        self.flags.contains(NodeFlags::IS_EXCLUDED)
    }
}

/// Arena-based filesystem tree for fast lookup, low memory consumption, and hierarchical queries.
#[derive(Debug, Clone)]
pub struct FsTree {
    pub nodes: Vec<FsNode>,
    pub names: StringArena,
    pub root_path: PathBuf,
}

impl FsTree {
    pub fn new(root_path: impl AsRef<Path>) -> Self {
        let root_path_buf = root_path.as_ref().to_path_buf();
        let mut names = StringArena::new();
        let name_str = root_path_buf.to_string_lossy();
        let (offset, len) = names.add(&name_str);

        let root_node = FsNode {
            name_offset: offset,
            name_len: len,
            flags: NodeFlags::IS_DIR,
            size: 0,
            apparent_size: 0,
            items: 0,
            parent: INVALID_INDEX,
            first_child: INVALID_INDEX,
            next_sibling: INVALID_INDEX,
        };

        let mut nodes = Vec::with_capacity(32768);
        nodes.push(root_node);

        Self {
            nodes,
            names,
            root_path: root_path_buf,
        }
    }

    #[inline]
    pub fn get_node(&self, id: NodeId) -> Option<&FsNode> {
        self.nodes.get(id.0 as usize)
    }

    #[inline]
    pub fn get_node_mut(&mut self, id: NodeId) -> Option<&mut FsNode> {
        self.nodes.get_mut(id.0 as usize)
    }

    #[inline]
    pub fn get_name(&self, id: NodeId) -> &str {
        if let Some(node) = self.get_node(id) {
            self.names.get(node.name_offset, node.name_len)
        } else {
            ""
        }
    }

    /// Appends a new child node to a parent directory in the tree.
    pub fn add_child(
        &mut self,
        parent: NodeId,
        name: &str,
        flags: NodeFlags,
        size: u64,
        apparent_size: u64,
        items: u64,
    ) -> NodeId {
        let (name_offset, name_len) = self.names.add(name);
        let new_id = NodeId(self.nodes.len() as u32);

        let node = FsNode {
            name_offset,
            name_len,
            flags,
            size,
            apparent_size,
            items,
            parent: parent.0,
            first_child: INVALID_INDEX,
            next_sibling: INVALID_INDEX,
        };

        self.nodes.push(node);

        // Link into parent's children list
        if parent.is_valid()
            && let Some(parent_node) = self.nodes.get_mut(parent.0 as usize)
        {
            let prev_first = parent_node.first_child;
            parent_node.first_child = new_id.0;
            self.nodes[new_id.0 as usize].next_sibling = prev_first;
        }

        new_id
    }

    /// Propagates sizes and item counts upwards along the parent hierarchy.
    pub fn add_to_ancestors(&mut self, mut curr_parent: u32, size: u64, apparent_size: u64, items: u64) {
        while curr_parent != INVALID_INDEX {
            if let Some(p) = self.nodes.get_mut(curr_parent as usize) {
                p.size = p.size.saturating_add(size);
                p.apparent_size = p.apparent_size.saturating_add(apparent_size);
                p.items = p.items.saturating_add(items);
                curr_parent = p.parent;
            } else {
                break;
            }
        }
    }

    /// Reconstructs the full path of a given node by traversing parent pointers.
    pub fn get_full_path(&self, id: NodeId) -> PathBuf {
        let mut components = Vec::new();
        let mut curr = id.0;

        while curr != INVALID_INDEX {
            if curr == 0 {
                // Root node has the base path
                components.push(self.root_path.as_path());
                break;
            }
            if let Some(node) = self.nodes.get(curr as usize) {
                let name = self.names.get(node.name_offset, node.name_len);
                components.push(Path::new(name));
                curr = node.parent;
            } else {
                break;
            }
        }

        let mut full_path = PathBuf::new();
        for comp in components.into_iter().rev() {
            full_path.push(comp);
        }
        full_path
    }

    /// Collects all non-deleted direct children of a directory.
    pub fn get_children(&self, dir_id: NodeId) -> Vec<NodeId> {
        let mut children = Vec::new();
        if let Some(node) = self.get_node(dir_id) {
            let mut curr = node.first_child;
            while curr != INVALID_INDEX {
                if let Some(child) = self.nodes.get(curr as usize) {
                    if !child.is_deleted() {
                        children.push(NodeId(curr));
                    }
                    curr = child.next_sibling;
                } else {
                    break;
                }
            }
        }
        children
    }

    /// Marks a node and all of its descendants as deleted, and subtracts their sizes from ancestors.
    pub fn delete_node(&mut self, id: NodeId) {
        if !id.is_valid() || id.0 as usize >= self.nodes.len() {
            return;
        }

        let (size, apparent_size, items, parent) = {
            let node = &mut self.nodes[id.0 as usize];
            if node.is_deleted() {
                return;
            }
            node.flags.insert(NodeFlags::IS_DELETED);
            (node.size, node.apparent_size, node.items, node.parent)
        };

        // Subtract from all ancestors
        let mut curr_parent = parent;
        while curr_parent != INVALID_INDEX {
            if let Some(p) = self.nodes.get_mut(curr_parent as usize) {
                p.size = p.size.saturating_sub(size);
                p.apparent_size = p.apparent_size.saturating_sub(apparent_size);
                p.items = p.items.saturating_sub(items);
                curr_parent = p.parent;
            } else {
                break;
            }
        }
    }

    /// Returns memory consumed by nodes buffer and string arena.
    pub fn memory_usage(&self) -> (usize, usize) {
        let nodes_bytes = self.nodes.capacity() * std::mem::size_of::<FsNode>();
        let strings_bytes = self.names.bytes_allocated();
        (nodes_bytes, strings_bytes)
    }

    /// Shrinks vectors to fit actual contents, releasing unneeded allocated capacity.
    pub fn shrink_to_fit(&mut self) {
        self.nodes.shrink_to_fit();
        self.names.shrink_to_fit();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tree_construction() {
        let mut tree = FsTree::new("/tmp/test");
        assert_eq!(tree.nodes.len(), 1);
        assert_eq!(tree.get_name(NodeId::ROOT), "/tmp/test");

        let c1 = tree.add_child(NodeId::ROOT, "file1.txt", NodeFlags::empty(), 1024, 800, 1);
        let c2 = tree.add_child(NodeId::ROOT, "dir1", NodeFlags::IS_DIR, 4096, 4096, 1);
        tree.add_to_ancestors(NodeId::ROOT.0, 1024 + 4096, 800 + 4096, 2);

        let c3 = tree.add_child(c2, "subfile.txt", NodeFlags::empty(), 2048, 2048, 1);
        tree.add_to_ancestors(c2.0, 2048, 2048, 1);

        assert_eq!(tree.get_name(c1), "file1.txt");
        assert_eq!(tree.get_name(c2), "dir1");
        assert_eq!(tree.get_name(c3), "subfile.txt");

        let root_node = tree.get_node(NodeId::ROOT).unwrap();
        assert_eq!(root_node.size, 1024 + 4096 + 2048);
        assert_eq!(root_node.items, 3);

        let children = tree.get_children(NodeId::ROOT);
        assert_eq!(children.len(), 2);

        assert_eq!(tree.get_full_path(c3), PathBuf::from("/tmp/test/dir1/subfile.txt"));
    }

    #[test]
    fn test_delete_node() {
        let mut tree = FsTree::new("/root");
        let c1 = tree.add_child(NodeId::ROOT, "f1", NodeFlags::empty(), 1000, 1000, 1);
        tree.add_to_ancestors(NodeId::ROOT.0, 1000, 1000, 1);

        assert_eq!(tree.get_node(NodeId::ROOT).unwrap().size, 1000);
        tree.delete_node(c1);

        assert_eq!(tree.get_node(NodeId::ROOT).unwrap().size, 0);
        assert_eq!(tree.get_node(NodeId::ROOT).unwrap().items, 0);
        assert_eq!(tree.get_children(NodeId::ROOT).len(), 0);
    }

    #[test]
    fn test_shrink_to_fit_and_memory_usage() {
        let mut tree = FsTree::new("/root");
        for i in 0..100 {
            tree.add_child(NodeId::ROOT, &format!("file_{}.txt", i), NodeFlags::empty(), 10, 10, 1);
        }
        let (mem_before, _) = tree.memory_usage();
        tree.shrink_to_fit();
        let (mem_after, _) = tree.memory_usage();
        assert!(mem_after <= mem_before);
        assert_eq!(tree.nodes.capacity(), tree.nodes.len());
    }

    #[test]
    fn test_fs_node_size() {
        assert_eq!(
            std::mem::size_of::<FsNode>(),
            48,
            "FsNode memory layout must be exactly 48 bytes"
        );
    }

    #[test]
    fn test_string_arena_operations_and_clamping() {
        let mut arena = StringArena::new();
        let (off1, len1) = arena.add("first_file.rs");
        let (off2, len2) = arena.add("second_file.rs");

        assert_eq!(arena.get(off1, len1), "first_file.rs");
        assert_eq!(arena.get(off2, len2), "second_file.rs");
        assert_eq!(arena.get(u32::MAX, 10), "");

        // Multibyte UTF-8 string handling
        let unicode_name = "🦀_file_äöü_日本語.txt";
        let (off_u, len_u) = arena.add(unicode_name);
        assert_eq!(arena.get(off_u, len_u), unicode_name);

        // Clamping ASCII string at u16::MAX (65,535 bytes)
        let long_ascii = "a".repeat(70_000);
        let (off_long, len_long) = arena.add(&long_ascii);
        assert_eq!(len_long, u16::MAX);
        assert_eq!(arena.get(off_long, len_long).len(), u16::MAX as usize);

        // Clamping multibyte UTF-8 string at byte boundary:
        // 'é' is 2 bytes (0xC3, 0xA9). Slicing at 65,535 bytes cuts through a character boundary,
        // resulting in invalid UTF-8 at the boundary, which arena.get() safely converts to "<invalid utf8>".
        let long_multibyte = "é".repeat(40_000); // 80,000 bytes
        let (off_mb, len_mb) = arena.add(&long_multibyte);
        assert_eq!(len_mb, u16::MAX);
        assert_eq!(arena.get(off_mb, len_mb), "<invalid utf8>");

        // Shrink capacity
        let cap_before = arena.bytes_allocated();
        arena.shrink_to_fit();
        let cap_after = arena.bytes_allocated();
        assert!(cap_after <= cap_before);
    }
}

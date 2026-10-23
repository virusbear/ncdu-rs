use ncdu_rs::app::{App, AppMode, DirEntry};
use ncdu_rs::scanner::{ScanOptions, start_scan};
use ncdu_rs::tree::NodeId;
use std::fs::{self, File};
use std::io::Write;

#[test]
fn test_hardlinks_and_deep_directory() {
    let temp_dir = std::env::temp_dir().join("ncdu_rs_deep_test");
    let _ = fs::remove_dir_all(&temp_dir);
    fs::create_dir_all(temp_dir.join("a/b/c/d")).unwrap();

    let file1_path = temp_dir.join("a/b/c/d/file1.bin");
    let mut f1 = File::create(&file1_path).unwrap();
    let data = vec![0xABu8; 1024 * 64]; // 64 KiB
    f1.write_all(&data).unwrap();
    drop(f1);

    // Create hard link to file1
    #[cfg(unix)]
    {
        let link_path = temp_dir.join("a/b/hardlink_to_file1.bin");
        fs::hard_link(&file1_path, &link_path).unwrap();
    }

    // Create symlink
    #[cfg(unix)]
    {
        let symlink_path = temp_dir.join("a/symlink_to_d");
        std::os::unix::fs::symlink(temp_dir.join("a/b/c/d"), &symlink_path).unwrap();
    }

    let handle = start_scan(temp_dir.clone(), ScanOptions::default());
    let tree = handle.wait_tree().expect("Tree should be generated");

    let root_node = tree.get_node(NodeId::ROOT).unwrap();
    assert!(root_node.items >= 4);
    assert!(root_node.apparent_size >= 64 * 1024);

    let _ = fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_one_file_system_option() {
    let temp_dir = std::env::temp_dir().join("ncdu_rs_one_fs_test");
    let _ = fs::remove_dir_all(&temp_dir);
    fs::create_dir_all(temp_dir.join("sub")).unwrap();
    fs::write(temp_dir.join("sub/test.txt"), "hello world").unwrap();

    let options = ScanOptions {
        same_filesystem: true,
        apparent_size_default: false,
        num_threads: 2,
    };

    let handle = start_scan(temp_dir.clone(), options);
    let tree = handle.wait_tree().expect("Tree should be generated");

    let root_node = tree.get_node(NodeId::ROOT).unwrap();
    assert!(root_node.items >= 2);

    let _ = fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_parent_directory_navigation() {
    let temp_dir = std::env::temp_dir().join("ncdu_rs_parent_nav_test");
    let _ = fs::remove_dir_all(&temp_dir);
    fs::create_dir_all(temp_dir.join("folder/nested")).unwrap();
    fs::write(temp_dir.join("folder/nested/data.txt"), "12345").unwrap();

    let options = ScanOptions::default();
    let handle = start_scan(temp_dir.clone(), options.clone());
    let tree = handle.wait_tree().expect("Tree should be generated");

    let mut app = App::new(temp_dir.clone(), options);
    app.tree = Some(tree);
    app.mode = AppMode::Browsing;
    app.update_active_items();

    // In root directory, no .. option
    assert_eq!(app.current_dir, NodeId::ROOT);
    assert!(!app.active_items.contains(&DirEntry::Parent));

    // Select the folder and enter
    let folder_id = app.selected_node().expect("Folder node must exist");
    app.enter_directory();
    assert_eq!(app.current_dir, folder_id);

    // In folder directory, first option must be .. (Parent)
    assert_eq!(app.active_items.first(), Some(&DirEntry::Parent));
    assert_eq!(app.selected_entry(), Some(DirEntry::Parent));

    // Navigating via Enter on .. goes back up to root
    app.enter_directory();
    assert_eq!(app.current_dir, NodeId::ROOT);
    assert!(!app.active_items.contains(&DirEntry::Parent));

    let _ = fs::remove_dir_all(&temp_dir);
}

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
        color_mode: ncdu_rs::format::ColorMode::Quantile,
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

#[test]
fn test_color_mode_integration() {
    let temp_dir = std::env::temp_dir().join("ncdu_rs_color_mode_test");
    let _ = fs::remove_dir_all(&temp_dir);
    fs::create_dir_all(&temp_dir).unwrap();
    fs::write(temp_dir.join("f1.txt"), "hello").unwrap();
    fs::write(temp_dir.join("f2.txt"), "world 12345").unwrap();

    let options = ScanOptions {
        same_filesystem: false,
        apparent_size_default: false,
        color_mode: ncdu_rs::format::ColorMode::Classic,
        num_threads: 2,
    };

    let handle = start_scan(temp_dir.clone(), options.clone());
    let tree = handle.wait_tree().expect("Tree should be generated");

    let mut app = App::new(temp_dir.clone(), options);
    app.tree = Some(tree);
    app.mode = AppMode::Browsing;
    app.update_active_items();

    assert_eq!(app.color_mode, ncdu_rs::format::ColorMode::Classic);
    app.toggle_color_mode();
    assert_eq!(app.color_mode, ncdu_rs::format::ColorMode::Quantile);
    assert!(app.status_message.as_ref().unwrap().0.contains("Quantile"));

    app.toggle_color_mode();
    assert_eq!(app.color_mode, ncdu_rs::format::ColorMode::Classic);
    assert!(app.status_message.as_ref().unwrap().0.contains("Classic"));

    let _ = fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_ui_rendering_and_help_modal() {
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;

    let temp_dir = std::env::temp_dir().join("ncdu_rs_ui_render_test");
    let _ = fs::remove_dir_all(&temp_dir);
    fs::create_dir_all(&temp_dir).unwrap();
    fs::write(temp_dir.join("small.txt"), "a").unwrap();
    fs::write(temp_dir.join("medium.txt"), "bbbbbbbbbb").unwrap();
    fs::write(temp_dir.join("large.txt"), vec![b'c'; 10000]).unwrap();

    let options = ScanOptions::default();
    let handle = start_scan(temp_dir.clone(), options.clone());
    let tree = handle.wait_tree().expect("Tree should be generated");

    let mut app = App::new(temp_dir.clone(), options);
    app.tree = Some(tree);
    app.mode = AppMode::Browsing;
    app.update_active_items();

    let backend = TestBackend::new(120, 30);
    let mut terminal = Terminal::new(backend).unwrap();

    // Draw main browser UI
    terminal.draw(|f| ncdu_rs::ui::draw(f, &app)).unwrap();
    let buffer = terminal.backend().buffer();
    let content = format!("{:?}", buffer);

    // Verify footer does NOT contain [g]Graph or [Enter]Open
    assert!(!content.contains("[g]Graph"), "Footer should not contain [g]Graph");
    assert!(!content.contains("[Enter]Open"), "Footer should not contain [Enter]Open");
    // Verify footer contains essential shortcut hints
    assert!(content.contains("[?]Help"), "Footer must contain [?]Help");
    assert!(content.contains("[Bksp/h]Up"), "Footer must contain [Bksp/h]Up");
    assert!(content.contains("[d]Delete"), "Footer must contain [d]Delete");
    assert!(content.contains("[i]Info"), "Footer must contain [i]Info");
    assert!(content.contains("[s]Sort"), "Footer must contain [s]Sort");
    assert!(content.contains("[a]Apparent"), "Footer must contain [a]Apparent");
    assert!(content.contains("[/]Filter"), "Footer must contain [/]Filter");
    assert!(content.contains("[b]Shell"), "Footer must contain [b]Shell");
    assert!(content.contains("[q]Quit"), "Footer must contain [q]Quit");

    // Open Help Modal and draw
    app.modal = ncdu_rs::app::ModalState::Help;
    terminal.draw(|f| ncdu_rs::ui::draw(f, &app)).unwrap();
    let help_buffer = terminal.backend().buffer();
    let help_content = format!("{:?}", help_buffer);

    // Verify help modal contains keybinding for color mode, graph cycle, and directory entry
    assert!(help_content.contains("Toggle color mode"), "Help modal should document color mode toggle");
    assert!(help_content.contains("Cycle graph mode"), "Help modal should document graph mode cycling");
    assert!(
        help_content.contains("Enter / → / l") && help_content.contains("Enter directory"),
        "Help modal should document Enter / → / l for directory entry"
    );

    let _ = fs::remove_dir_all(&temp_dir);
}

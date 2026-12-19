use std::path::{Path, PathBuf};
fn resolve_video_file(path: &str, resource_dir: Option<&Path>) -> Option<PathBuf> {
    let path = PathBuf::from(path);
    if path.is_file() {
        return Some(path);
    }
    let root = resource_dir?;
    [root.join(&path), root.join("resources").join(&path)]
        .into_iter()
        .find(|candidate| candidate.is_file())
}

    #[test]
    fn video_resource_resolution_finds_bundled_and_custom_files() {
        let root = std::env::temp_dir().join(format!("tts-video-resolver-{}", std::process::id()));
        std::fs::create_dir_all(root.join("resources")).unwrap();
        let bundled = root.join("resources/tshub_baner.mp4");
        std::fs::write(&bundled, b"fixture").unwrap();
        assert_eq!(resolve_video_file("tshub_baner.mp4", Some(&root)), Some(bundled.clone()));
        assert_eq!(resolve_video_file("resources/tshub_baner.mp4", Some(&root)), Some(bundled));
        let custom = root.join("custom.mp4");
        std::fs::write(&custom, b"fixture").unwrap();
        assert_eq!(resolve_video_file(custom.to_str().unwrap(), None), Some(custom.clone()));
        assert_eq!(resolve_video_file("custom.mp4", Some(&root)), Some(custom));
        assert_eq!(resolve_video_file("missing.mp4", Some(&root)), None);
        std::fs::remove_dir_all(root).unwrap();
    }


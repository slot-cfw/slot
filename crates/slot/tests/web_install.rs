use std::collections::HashMap;
use std::path::Path;

use slot::web_install::install_web;

fn assets(files: &[(&str, &str)]) -> (Vec<u8>, HashMap<String, Vec<u8>>) {
    let list = files
        .iter()
        .map(|(path, body)| format!("{}  {path}\n", body.len()))
        .collect::<String>()
        .into_bytes();
    let map = files
        .iter()
        .map(|(p, b)| (format!("web/{p}"), b.as_bytes().to_vec()))
        .collect();
    (list, map)
}

fn run(root: &Path, list: &[u8], map: &HashMap<String, Vec<u8>>) -> bool {
    install_web(root, list, |p| map.get(p).cloned())
}

#[test]
fn a_missing_asset_leaves_the_stamp_unwritten_so_the_next_start_retries() {
    let d = tempfile::tempdir().unwrap();
    let (list, mut map) = assets(&[("index.html", "<html>"), ("a.js", "js")]);
    map.remove("web/a.js");
    assert!(!run(d.path(), &list, &map));
    map.insert("web/a.js".into(), b"js".to_vec());
    assert!(run(d.path(), &list, &map));
}

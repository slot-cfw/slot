mod common;

use common::tmp_root_with_carts;
use slot_store::{read_shortcuts, write_shortcuts, Binding, Device, Shortcut, ShortcutKeys};

#[test]
fn a_binding_for_a_deleted_shortcut_is_ignored() {
    let d = tmp_root_with_carts(&["Emerald"]);
    let mut s = ShortcutKeys::default();
    s.set(Shortcut::Screenshot, Binding::plain(Device::X));
    write_shortcuts(d.path(), &s).unwrap();
    let path = d.path().join("Config/shortcuts.txt");
    let mut text = std::fs::read_to_string(&path).unwrap();
    text.push_str("shader_next=a\nblue_light_up=b\n");
    std::fs::write(&path, text).unwrap();
    let read = read_shortcuts(d.path());
    assert_eq!(read.get(Shortcut::Screenshot), Binding::plain(Device::X));
    assert_eq!(read.get(Shortcut::BlueLightUp), Binding::plain(Device::B));
}

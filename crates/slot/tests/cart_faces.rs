use slot::app::App;
use slot_store::{Cart, Platform};
use slot_ui::TexId;

fn cart(platform: Platform, stem: &str) -> Cart {
    Cart {
        platform,
        stem: stem.into(),
        rom: format!("/x/{stem}.gba").into(),
        label: None,
        title: String::new(),
        code: String::new(),
        shell: None,
        tags: Vec::new(),
    }
}

fn library(gba: usize, gb: usize) -> App {
    let mut carts: Vec<Cart> = (0..gba)
        .map(|i| cart(Platform::Gba, &format!("G{i:04}")))
        .collect();
    carts.extend((0..gb).map(|i| cart(Platform::Gb, &format!("B{i:04}"))));
    App::new(carts)
}

#[test]
fn a_big_library_holds_only_nearby_faces() {
    {
        let app = library(500, 0);
        let wants = app.face_wants();
        assert_eq!(
            wants.len(),
            17,
            "eight either side of the selected cart, and it"
        );
        let screen: Vec<usize> = wants
            .iter()
            .filter(|w| w.on_screen)
            .map(|w| w.index)
            .collect();
        assert_eq!(screen, vec![0, 1, 499, 2, 498, 3, 497]);
        assert!(
            wants[..7].iter().all(|w| w.on_screen),
            "an off-screen cart was asked for before an on-screen one"
        );
    }
    {
        let mut app = library(500, 0);
        let gba = app.face_wants()[0].shelf;
        app.set_cart_face(gba, 0, TexId::from_raw(1));
        app.set_cart_face(gba, 12, TexId::from_raw(2));
        app.set_cart_face(gba, 13, TexId::from_raw(3));
        app.set_cart_face(gba, 250, TexId::from_raw(4));
        let mut shed = app.shed_faces();
        shed.sort_by_key(|t| format!("{t:?}"));
        assert_eq!(shed, vec![TexId::from_raw(3), TexId::from_raw(4)]);
        assert!(app.shed_faces().is_empty());
    }
}

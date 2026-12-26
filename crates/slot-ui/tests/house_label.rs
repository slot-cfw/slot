mod tag {
    use slot_store::Platform;
    use slot_ui::house_label::{logo_tag, Label};

    fn wheel() -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut out, 40, 20);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            enc.write_header()
                .unwrap()
                .write_image_data(&[255, 255, 255, 255].repeat(40 * 20))
                .unwrap();
        }
        out
    }

    #[test]
    fn only_labels_slot_composed_carry_a_tag() {
        {
            let label = Label::from_png(&wheel(), [0x12, 0x34, 0x56], Platform::Gba, None).unwrap();
            assert_eq!(logo_tag(&label.png()), Some([0x12, 0x34, 0x56]));
        }
        {
            assert_eq!(logo_tag(&wheel()), None);
            assert_eq!(logo_tag(b"not a png"), None);
        }
        {
            use slot_ui::house_label::{label_tag, text_png, LabelTag};
            let png = text_png(&[10, 20, 30, 255].repeat(4), 2, 2, [10, 20, 30]);
            assert_eq!(label_tag(&png), Some(LabelTag::Text([10, 20, 30])));
            assert_eq!(logo_tag(&png), None);
        }
        {
            let label = Label::full(&wheel(), Platform::Gba).unwrap();
            assert_eq!(logo_tag(&label.png()), None);
        }
        {
            assert_eq!(logo_tag(&with_text(b"slot-label\0logo 000000")), None);
        }
        {
            assert_eq!(logo_tag(&with_text(b"slot-label")), None);
            assert_eq!(logo_tag(&with_text(b"slot-label\0")), None);
        }
    }

    fn with_text(text: &[u8]) -> Vec<u8> {
        let w = wheel();
        let mut out = w[..33].to_vec();
        out.extend_from_slice(&(text.len() as u32).to_be_bytes());
        out.extend_from_slice(b"tEXt");
        out.extend_from_slice(text);
        out.extend_from_slice(&[0; 4]);
        out.extend_from_slice(&w[33..]);
        out
    }
}

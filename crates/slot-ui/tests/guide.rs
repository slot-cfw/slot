use slot_store::GuideSpot;
use slot_ui::{Canvas, Guide, GUIDE_ZOOMS};

const WIDE: Canvas = Canvas { w: 720.0, h: 480.0 };
fn lines(n: usize, width: usize) -> Vec<String> {
    (0..n)
        .map(|i| format!("{i:<width$}").replace(' ', "x"))
        .collect()
}

#[test]
fn a_saved_guide_spot_reopens_safely() {
    {
        let spot = GuideSpot {
            line: 9999,
            col: 9999,
            zoom: 200,
            wrap: false,
        };
        let g = Guide::new(lines(50, 100), Some(spot), WIDE);
        assert_eq!(g.spot().zoom as usize, GUIDE_ZOOMS.len() - 1);
        assert_eq!(g.spot().line as usize, 50 - g.rows(WIDE));
        assert_eq!(g.spot().col as usize, 100 - g.cols(WIDE));
    }
    {
        let lines: Vec<String> = (0..100).map(|i| format!("{i} {}", prose(60))).collect();
        let mut g = Guide::new(lines.clone(), None, WIDE);
        g.toggle_wrap(WIDE);
        g.scroll(200, WIDE);
        let spot = g.spot();
        let top = g.visible_text(0).unwrap().to_string();
        let back = Guide::new(lines, Some(spot), WIDE);
        assert!(back.wrap());
        assert_eq!(back.visible_text(0), Some(top.as_str()));
        assert_eq!(back.spot(), spot);
    }
}

fn prose(words: usize) -> String {
    vec!["word"; words].join(" ")
}

#[test]
fn wrapping_any_line_keeps_all_its_text_and_ends() {
    {
        let mut g = Guide::new(vec![prose(200)], None, WIDE);
        g.zoom_by(7, WIDE);
        assert_eq!(g.view(WIDE).col, 0);
        g.toggle_wrap(WIDE);
        g.pan(1, WIDE);
        assert_eq!(g.view(WIDE).col, 0);
        let cols = g.cols(WIDE);
        let mut seen = 0;
        let mut rows = 0;
        while let Some(text) = g.visible_text(rows) {
            assert!(text.chars().count() <= cols, "{text:?}");
            assert!(!text.starts_with(' ') && !text.ends_with(' '), "{text:?}");
            seen += text.split_whitespace().count();
            assert!(text.split_whitespace().all(|w| w == "word"), "{text:?}");
            rows += 1;
        }
        assert_eq!(seen, 200);
    }
    {
        let long = "x".repeat(300);
        let mut g = Guide::new(vec![long, String::new(), "end".into()], None, WIDE);
        g.toggle_wrap(WIDE);
        let cols = g.cols(WIDE);
        assert_eq!(g.visible_text(0).unwrap().len(), cols);
        let rows = 300usize.div_ceil(cols);
        assert_eq!(g.visible_text(rows), Some(""));
        assert_eq!(g.visible_text(rows + 1), Some("end"));
    }
    {
        let line = format!("{}{}", " ".repeat(70), prose(60));
        let mut g = Guide::new(vec![line], None, WIDE);
        g.toggle_wrap(WIDE);
        let cols = g.cols(WIDE);
        let mut row = 1;
        while let Some(text) = g.visible_text(row) {
            assert_eq!(g.visible_indent(row), Some(cols / 2));
            assert!(text.chars().count() + cols / 2 <= cols, "{text:?}");
            row += 1;
        }
    }
}

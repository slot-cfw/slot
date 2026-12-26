use slot_ui::{Canvas, ShotViewer};

const C720: Canvas = Canvas { w: 720.0, h: 480.0 };

fn viewer(n: usize) -> ShotViewer {
    ShotViewer::new(
        (0..n)
            .map(|i| {
                let stamp = format!("2026-10-22_17-30-{:02}", 59 - i);
                slot_store::ShotEntry {
                    path: format!("{stamp}.png").into(),
                    stamp,
                }
            })
            .collect(),
    )
}

#[test]
fn deleting_shots_removes_only_the_chosen_ones() {
    {
        let mut v = viewer(7);
        for _ in 0..2 {
            v.grid_move(0, 1, C720);
        }
        assert_eq!((v.index, v.top_row()), (6, 1));
        v.remove_selected(C720);
        assert_eq!(v.index, 5);
        assert_eq!(v.top_row(), 0);
    }
    {
        let mut v = viewer(3);
        v.toggle_selecting();
        v.tick_selected();
        v.toggle_selecting();
        assert_eq!(v.ticked_count(), 0);
        assert_eq!(v.count_text(), "1 of 3");
    }
    {
        let mut v = viewer(7);
        let keep: Vec<String> = [0, 2, 3, 6]
            .iter()
            .map(|&i| v.entries[i].stamp.clone())
            .collect();
        v.toggle_selecting();
        for i in [1, 4, 5] {
            v.index = i;
            v.tick_selected();
        }
        let gone = v.remove_ticked(C720);
        assert_eq!(gone.len(), 3);
        assert_eq!(
            v.entries
                .iter()
                .map(|e| e.stamp.clone())
                .collect::<Vec<_>>(),
            keep
        );
        assert!(!v.selecting());
        assert_eq!(v.index, 1);
        assert_eq!(v.ticked_count(), 0);
    }
    {
        let mut v = thumbed(6);
        v.toggle_selecting();
        for i in [0, 2, 4] {
            v.index = i;
            v.tick_selected();
        }
        v.remove_ticked(C720);
        let kept: Vec<_> = (0..3).map(|i| v.thumb(i).map(|t| t.0)).collect();
        assert_eq!(kept, [101, 103, 105].map(|i| Some(TexId::from_raw(i))));
    }
}

use slot_ui::TexId;

fn thumbed(n: usize) -> ShotViewer {
    let mut v = viewer(n);
    for i in 0..n {
        let path = v.entries[i].path.clone();
        v.set_thumb(&path, Some((TexId::from_raw(100 + i), 218, 145)));
    }
    v
}

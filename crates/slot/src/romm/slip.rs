use slot_ui::{receipt_wrap, ReceiptLine};

use super::RommIssue;

const RULE: &str = "- - - - - - - - - - - - - -";

fn line(text: &str, px: f32, gap: usize) -> ReceiptLine {
    ReceiptLine {
        text: text.to_string(),
        px,
        gap,
    }
}

pub fn issue_slip(issues: &[RommIssue], stamp: &str) -> Vec<ReceiptLine> {
    let mut lines = vec![
        line("RomM Report", 22.0, 24),
        line(stamp, 12.0, 16),
        line(RULE, 12.0, 16),
    ];
    for issue in issues {
        for name in receipt_wrap(&issue.what, 16.0) {
            lines.push(line(&name, 16.0, 19));
        }
        lines.push(line(&format!("* {} *", issue.why), 13.0, 16));
        for text in receipt_wrap(&issue.detail, 12.0) {
            lines.push(line(&text, 12.0, 14));
        }
        lines.push(line(RULE, 12.0, 16));
    }
    lines
}

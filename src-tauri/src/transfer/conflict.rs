use std::time::Duration;

use serde::{Deserialize, Serialize};
use similar::{Algorithm, ChangeTag, TextDiff};

const CONTEXT_LINES: usize = 3;
const MAX_LINES: usize = 400;
const MAX_LINE_CHARS: usize = 400;
const DIFF_TIMEOUT: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LineKind {
    Same,
    Added,
    Removed,
}

#[derive(Debug, Clone, Serialize)]
pub struct Part {
    pub text: String,
    pub mark: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Line {
    pub kind: LineKind,
    pub old: Option<usize>,
    pub new: Option<usize>,
    pub parts: Vec<Part>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Hunk {
    pub lines: Vec<Line>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Changes {
    pub added: usize,
    pub removed: usize,
    pub hunks: Vec<Hunk>,
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Conflict {
    pub id: usize,
    pub name: String,
    pub folder: String,
    pub path: String,
    pub original: String,
    pub existing_size: u64,
    pub existing_modified: u64,
    pub incoming_size: u64,
    pub changes: Changes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Resolution {
    Replace,
    KeepBoth,
    Skip,
}

pub fn normalize(data: &[u8]) -> String {
    let text = String::from_utf8_lossy(data);
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    text.replace("\r\n", "\n")
}

pub fn same_content(existing: &[u8], incoming: &[u8]) -> bool {
    existing == incoming || normalize(existing) == normalize(incoming)
}

fn clip(parts: &mut Vec<Part>) -> bool {
    let mut left = MAX_LINE_CHARS;
    let mut clipped = false;
    parts.retain_mut(|part| {
        if left == 0 {
            clipped = true;
            return false;
        }
        let count = part.text.chars().count();
        if count > left {
            part.text = part.text.chars().take(left).collect();
            part.text.push('…');
            clipped = true;
            left = 0;
        } else {
            left -= count;
        }
        true
    });
    clipped
}

pub fn compare(existing: &str, incoming: &str) -> Changes {
    let diff = TextDiff::configure()
        .algorithm(Algorithm::Patience)
        .timeout(DIFF_TIMEOUT)
        .diff_lines(existing, incoming);

    let (mut added, mut removed) = (0, 0);
    for change in diff.iter_all_changes() {
        match change.tag() {
            ChangeTag::Insert => added += 1,
            ChangeTag::Delete => removed += 1,
            ChangeTag::Equal => {}
        }
    }

    let mut hunks = Vec::new();
    let mut shown = 0;
    let mut truncated = false;
    'groups: for group in diff.grouped_ops(CONTEXT_LINES) {
        let mut lines = Vec::new();
        for op in &group {
            for change in diff.iter_inline_changes(op) {
                if shown >= MAX_LINES {
                    truncated = true;
                    if !lines.is_empty() {
                        hunks.push(Hunk { lines });
                    }
                    break 'groups;
                }
                let kind = match change.tag() {
                    ChangeTag::Insert => LineKind::Added,
                    ChangeTag::Delete => LineKind::Removed,
                    ChangeTag::Equal => LineKind::Same,
                };
                let mut parts: Vec<Part> = change
                    .iter_strings_lossy()
                    .map(|(mark, text)| Part {
                        text: text.trim_end_matches(['\n', '\r']).to_string(),
                        mark: mark && kind != LineKind::Same,
                    })
                    .filter(|part| !part.text.is_empty())
                    .collect();
                truncated |= clip(&mut parts);
                lines.push(Line {
                    kind,
                    old: change.old_index().map(|i| i + 1),
                    new: change.new_index().map(|i| i + 1),
                    parts,
                });
                shown += 1;
            }
        }
        hunks.push(Hunk { lines });
    }

    Changes {
        added,
        removed,
        hunks,
        truncated,
    }
}

pub fn unavailable() -> Changes {
    Changes {
        added: 0,
        removed: 0,
        hunks: Vec::new(),
        truncated: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn treats_line_endings_and_bom_as_equal() {
        assert!(same_content(b"a\nb\n", b"a\nb\n"));
        assert!(same_content(b"a\r\nb\r\n", b"a\nb\n"));
        assert!(same_content("\u{feff}a\nb".as_bytes(), b"a\nb"));
        assert!(!same_content(b"a\nb", b"a\nc"));
        assert!(!same_content(b"a\nb", b"a\nb\n"));
    }

    #[test]
    fn reports_changed_lines_with_context() {
        let old = "# Judul\n\nsatu\ndua\ntiga\nempat\nlima\nenam\ntujuh\ndelapan\n";
        let new = "# Judul\n\nsatu\ndua\ntiga\nempat\nlima\nenam\ntujuh\nsembilan\nsepuluh\n";
        let changes = compare(old, new);
        assert_eq!((changes.added, changes.removed), (2, 1));
        assert!(!changes.truncated);
        assert_eq!(changes.hunks.len(), 1);
        let kinds: Vec<_> = changes.hunks[0].lines.iter().map(|l| l.kind).collect();
        assert_eq!(
            kinds,
            [
                LineKind::Same,
                LineKind::Same,
                LineKind::Same,
                LineKind::Removed,
                LineKind::Added,
                LineKind::Added
            ]
        );
        let removed = &changes.hunks[0].lines[3];
        assert_eq!((removed.old, removed.new), (Some(10), None));
        assert_eq!(changes.hunks[0].lines[4].new, Some(10));
    }

    #[test]
    fn marks_changed_words() {
        let changes = compare("Rapat hari Senin pukul 9\n", "Rapat hari Selasa pukul 9\n");
        let lines = &changes.hunks[0].lines;
        assert_eq!(lines.len(), 2);
        let marked: Vec<_> = lines
            .iter()
            .flat_map(|l| l.parts.iter().filter(|p| p.mark).map(|p| p.text.as_str()))
            .collect();
        assert_eq!(marked, ["Senin", "Selasa"]);
        let whole: String = lines[1].parts.iter().map(|p| p.text.as_str()).collect();
        assert_eq!(whole, "Rapat hari Selasa pukul 9");
    }

    #[test]
    fn limits_large_diffs() {
        let old: String = (0..2000).map(|i| format!("baris {i}\n")).collect();
        let new: String = (0..2000).map(|i| format!("ubah {i}\n")).collect();
        let changes = compare(&old, &new);
        assert_eq!((changes.added, changes.removed), (2000, 2000));
        assert!(changes.truncated);
        let shown: usize = changes.hunks.iter().map(|h| h.lines.len()).sum();
        assert_eq!(shown, MAX_LINES);
        let long = compare("a\n", &format!("{}\n", "x".repeat(5000)));
        assert!(long.truncated);
        assert!(long.hunks[0].lines[1].parts[0].text.chars().count() <= MAX_LINE_CHARS + 1);
    }
}

//! Which archive members are pages, in what order, and which paths are unsafe.

use std::cmp::Ordering;

/// The extensions of image members, lowercase.
const PLAYABLE_EXTENSIONS: [&str; 11] = [
    "jpeg", "jpg", "png", "gif", "webp", "bmp", "ico", "wbmp", "heic", "heif", "avif",
];

/// The lowercase extension of a member whose name ends in a known image
/// extension, in any letter case.
pub(super) fn playable_extension(name: &str) -> Option<&'static str> {
    let extension = name.rsplit_once('.')?.1;
    PLAYABLE_EXTENSIONS
        .into_iter()
        .find(|candidate| extension.eq_ignore_ascii_case(candidate))
}

/// Whether a member name is absolute, names a drive or climbs out of its
/// directory.
pub(super) fn is_unsafe_path(name: &str) -> bool {
    let bytes = name.as_bytes();
    name.starts_with(['/', '\\'])
        || (bytes.len() > 1 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':')
        || name.split(['/', '\\']).any(|component| component == "..")
}

/// Orders names with runs of digits compared as numbers: shorter numbers
/// first, then by digits, then by the number of leading zeros.
pub(super) fn natural_compare(left: &str, right: &str) -> Ordering {
    let (left, right) = (left.as_bytes(), right.as_bytes());
    let (mut left_at, mut right_at) = (0, 0);
    while left_at < left.len() && right_at < right.len() {
        if left[left_at].is_ascii_digit() && right[right_at].is_ascii_digit() {
            let left_end = digits_end(left, left_at);
            let right_end = digits_end(right, right_at);
            let (left_number, right_number) = (
                trim_zeros(&left[left_at..left_end]),
                trim_zeros(&right[right_at..right_end]),
            );
            let ordering = left_number
                .len()
                .cmp(&right_number.len())
                .then_with(|| left_number.cmp(right_number))
                .then_with(|| (left_end - left_at).cmp(&(right_end - right_at)));
            if ordering != Ordering::Equal {
                return ordering;
            }
            (left_at, right_at) = (left_end, right_end);
        } else {
            let ordering = left[left_at].cmp(&right[right_at]);
            if ordering != Ordering::Equal {
                return ordering;
            }
            left_at += 1;
            right_at += 1;
        }
    }
    left.len().cmp(&right.len())
}

fn digits_end(bytes: &[u8], mut at: usize) -> usize {
    while at < bytes.len() && bytes[at].is_ascii_digit() {
        at += 1;
    }
    at
}

/// The digits without leading zeros; a run of zeros keeps its last one.
fn trim_zeros(digits: &[u8]) -> &[u8] {
    digits
        .iter()
        .position(|digit| *digit != b'0')
        .map_or(&digits[digits.len() - 1..], |first| &digits[first..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_members_are_recognized_by_extension_in_any_case() {
        assert_eq!(playable_extension("a/b/01.JPG"), Some("jpg"));
        assert_eq!(playable_extension("cover.WebP"), Some("webp"));
        assert_eq!(playable_extension("notes.txt"), None);
        assert_eq!(playable_extension("png"), None);
    }

    #[test]
    fn unsafe_paths_are_absolute_drive_or_parent_names() {
        for name in [
            "/etc/a.png",
            "\\share\\a.png",
            "C:a.png",
            "a/../b.png",
            "..\\b.png",
        ] {
            assert!(is_unsafe_path(name), "{name}");
        }
        for name in ["a/b.png", "a..b/c.png", "1:a.png", "x"] {
            assert!(!is_unsafe_path(name), "{name}");
        }
    }

    #[test]
    fn digit_runs_compare_as_numbers() {
        let mut names = [
            "p10.png", "p2.png", "p02.png", "p1.png", "a.png", "p10a.png", "p10",
        ];
        names.sort_by(|left, right| natural_compare(left, right));
        assert_eq!(
            names,
            [
                "a.png", "p1.png", "p2.png", "p02.png", "p10", "p10.png", "p10a.png"
            ]
        );
        assert_eq!(natural_compare("p0.png", "p00.png"), Ordering::Less);
        assert_eq!(natural_compare("same", "same"), Ordering::Equal);
    }
}

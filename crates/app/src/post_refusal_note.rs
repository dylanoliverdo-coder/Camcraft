//! What a refused post says about the file at its target (#6239): a refusal
//! writes nothing, so a file already there is unchanged. Provenance:
//! our own wording over the all-or-nothing write of `posting_write` (#5852).

use std::fmt::Display;
use std::path::Path;

/// A rollback that failed leaves a previous file out of place; the error text
/// already says so, and a "unchanged" clause would then be false.
const NOT_RESTORED: &str = "not all restored";

/// `reason` with one clause on `target`, for an MCP or script error: nothing
/// was written there, and a file already there (a program of an earlier post,
/// or a file the user made) is unchanged. A folder or a missing path gets only
/// "nothing was written".
pub fn refused(reason: impl Display, target: &Path) -> String {
    let reason = reason.to_string();
    if reason.contains(NOT_RESTORED) {
        return reason;
    }
    let note = if target.is_file() {
        format!("nothing was written; a file already at {} is unchanged", target.display())
    } else {
        format!("nothing was written to {}", target.display())
    };
    format!("{reason} ({note})")
}

/// [`refused`] for a post of one file per operation into `dir`. It says only
/// that nothing was written: it cannot know which earlier files stand (#6253).
pub fn refused_in_folder(reason: impl Display, dir: &Path) -> String {
    let reason = reason.to_string();
    if reason.contains(NOT_RESTORED) {
        return reason;
    }
    format!("{reason} (nothing was written to {})", dir.display())
}

/// The status line of a refused post: the state word, no reason and no path
/// (owner rule, #6176 comment 7557130513). The reason is a row of the Issues
/// card and the text of the refusal window; the MCP and script errors carry
/// the path. A failed restore says so instead of "nothing was written".
pub fn status_line(reason: impl Display) -> String {
    if reason.to_string().contains(NOT_RESTORED) {
        return format!("Post refused ({NOT_RESTORED})");
    }
    "Post refused (nothing was written)".to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_at_the_target_is_named_as_unchanged() {
        let dir = tempfile::tempdir().expect("temp dir");
        let old = dir.path().join("job.nc");
        std::fs::write(&old, "OLD").expect("old file");
        let text = refused("no operations to post", &old);
        assert!(text.starts_with("no operations to post ("), "{text}");
        assert!(text.contains(&format!("a file already at {} is unchanged", old.display())), "{text}");
        assert!(!text.contains("earlier post"), "it does not guess where the file came from: {text}");
        assert_eq!(std::fs::read_to_string(&old).expect("read"), "OLD");
    }

    #[test]
    fn a_missing_path_or_a_folder_is_not_called_a_file() {
        let dir = tempfile::tempdir().expect("temp dir");
        for target in [dir.path().join("none.nc"), dir.path().to_path_buf()] {
            let text = refused("no operations to post", &target);
            assert!(text.contains(&format!("nothing was written to {}", target.display())), "{text}");
            assert!(!text.contains("unchanged"), "{text}");
        }
    }

    #[test]
    fn a_folder_post_says_only_that_nothing_was_written() {
        let text = refused_in_folder("post blocked - x", Path::new("out"));
        assert_eq!(text, "post blocked - x (nothing was written to out)");
    }

    #[test]
    fn the_status_line_is_short_and_has_no_path() {
        assert_eq!(status_line("no operations to post"), "Post refused (nothing was written)");
        let why = "cannot write a: x; the previous files were not all restored: b";
        assert_eq!(status_line(why), "Post refused (not all restored)", "the reason stays out of the line");
    }

    #[test]
    fn a_failed_restore_gets_no_clause() {
        let why = "cannot write a: x; the previous files were not all restored: b";
        assert_eq!(refused(why, Path::new("a")), why);
        assert_eq!(refused_in_folder(why, Path::new("a")), why);
        assert_eq!(status_line(why), "Post refused (not all restored)");
    }
}

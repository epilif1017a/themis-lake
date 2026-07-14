//! Defensive checks for paths read from external sources.
//!
//! Sources can be arbitrary git repos or user-supplied folders, so anything
//! relative path we hand to a writer must not contain `..` segments — otherwise
//! a malicious or careless input could write outside the target root.

use std::path::Path;

/// Returns `true` if `relative` contains a `..` component or is absolute.
pub fn is_unsafe(relative: &str) -> bool {
    let p = Path::new(relative);
    if p.is_absolute() {
        return true;
    }
    p.components().any(|c| {
        matches!(
            c,
            std::path::Component::ParentDir | std::path::Component::RootDir
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_traversal_and_absolute() {
        assert!(is_unsafe("../etc/passwd"));
        assert!(is_unsafe("a/../b"));
        assert!(is_unsafe("/abs/path"));
    }

    #[test]
    fn allows_normal_paths() {
        assert!(!is_unsafe("create-table/SKILL.md"));
        assert!(!is_unsafe("nested/dir/file.md"));
    }
}

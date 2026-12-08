//! Single source of truth for the application version.
//!
//! The value comes from `Cargo.toml`; nothing else needs to be edited when the
//! version changes. `build.rs` embeds the same value into the Windows resource.

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
mod tests {
    use super::VERSION;

    #[test]
    fn changelog_documents_the_current_version() {
        let changelog = include_str!("../CHANGELOG.md");
        let expected = format!("[{VERSION}]");
        let documented = changelog.lines().any(|line| {
            let line = line.trim_start();
            line.starts_with("## ") && line.contains(&expected)
        });
        assert!(
            documented,
            "CHANGELOG.md needs a '## {expected}' entry when the version changes"
        );
    }
}

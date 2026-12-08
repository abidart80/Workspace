//! Project-switcher core logic.
//!
//! This module owns the persisted project list and every pure operation the
//! switcher needs: legacy migration, path de-duplication, recency ordering,
//! display-name renaming, removal, name validation and relative timestamps.
//!
//! Part 2 of the project-manager work keeps this module deliberately UI-free.
//! The Slint overlay and the main-window wiring arrive in Part 3.

#![allow(dead_code)] // Wired into the UI in Part 3.

use crate::models::ProjectEntry;
use std::fs;
use std::path::{Path, PathBuf};

/// Upper bound for the persisted project list.
pub const MAX_PROJECTS: usize = 24;

/// Normalise a path for comparison.
///
/// Windows paths are case-insensitive and accept both separators, so compare
/// them lower-cased with `/` folded to `\`. Trailing separators are ignored.
pub fn path_key(path: &str) -> String {
    let trimmed = path.trim();
    let without_trailing = trimmed.trim_end_matches(|c| c == '\\' || c == '/');
    let base = if without_trailing.is_empty() {
        trimmed
    } else {
        without_trailing
    };

    if cfg!(target_os = "windows") {
        base.replace('/', "\\").to_ascii_lowercase()
    } else {
        base.to_string()
    }
}

/// Human label for a project path, defaulting to the folder name.
pub fn display_name_for_path(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| path.trim().to_string())
}

/// File name (including extension) for a remembered note path.
pub fn note_label(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default()
}

/// Build project entries from the legacy `recent_vaults` list.
///
/// Keeps the legacy ordering, drops blanks, de-duplicates by [`path_key`] and
/// marks the timestamp as unknown (`0`).
pub fn seed_from_recent(recent: &[String]) -> Vec<ProjectEntry> {
    let mut projects: Vec<ProjectEntry> = Vec::new();
    for path in recent {
        let trimmed = path.trim();
        if trimmed.is_empty() {
            continue;
        }
        let key = path_key(trimmed);
        if projects
            .iter()
            .any(|project| path_key(&project.path) == key)
        {
            continue;
        }
        projects.push(ProjectEntry {
            path: trimmed.to_string(),
            name: display_name_for_path(trimmed),
            last_opened: 0,
            last_note: None,
        });
        if projects.len() >= MAX_PROJECTS {
            break;
        }
    }
    projects
}

/// Find a project by path, ignoring Windows case differences.
pub fn find_project<'a>(projects: &'a [ProjectEntry], path: &str) -> Option<&'a ProjectEntry> {
    let key = path_key(path);
    projects.iter().find(|project| path_key(&project.path) == key)
}

fn find_project_index(projects: &[ProjectEntry], path: &str) -> Option<usize> {
    let key = path_key(path);
    projects
        .iter()
        .position(|project| path_key(&project.path) == key)
}

/// Record that a project was opened.
///
/// Existing entries keep their custom display name and remembered note, get the
/// new path spelling and timestamp, and move to the front. New entries are
/// inserted at the front with a folder-name label. Returns `true` if the
/// project was newly added.
pub fn touch_project(projects: &mut Vec<ProjectEntry>, path: &str, opened: i64) -> bool {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return false;
    }

    if let Some(index) = find_project_index(projects, trimmed) {
        let mut entry = projects.remove(index);
        entry.path = trimmed.to_string();
        entry.last_opened = opened;
        if entry.name.trim().is_empty() {
            entry.name = display_name_for_path(trimmed);
        }
        projects.insert(0, entry);
        return false;
    }

    projects.insert(
        0,
        ProjectEntry {
            path: trimmed.to_string(),
            name: display_name_for_path(trimmed),
            last_opened: opened,
            last_note: None,
        },
    );
    projects.truncate(MAX_PROJECTS);
    true
}

/// Change the display label only. The folder on disk is never touched.
pub fn rename_project(projects: &mut [ProjectEntry], path: &str, name: &str) -> bool {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return false;
    }
    let Some(index) = find_project_index(projects, path) else {
        return false;
    };
    projects[index].name = trimmed.to_string();
    true
}

/// Forget a project. Files on disk stay untouched.
pub fn remove_project(projects: &mut Vec<ProjectEntry>, path: &str) -> bool {
    match find_project_index(projects, path) {
        Some(index) => {
            projects.remove(index);
            true
        }
        None => false,
    }
}

/// Remember the last note opened inside a project.
pub fn set_last_note(projects: &mut [ProjectEntry], path: &str, note: Option<&str>) {
    let Some(index) = find_project_index(projects, path) else {
        return;
    };
    projects[index].last_note = note
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
}

/// Sort by most recently opened, then by display name.
pub fn sort_by_recency(projects: &mut [ProjectEntry]) {
    projects.sort_by(|a, b| {
        b.last_opened
            .cmp(&a.last_opened)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
}

/// Validate a new project folder name.
///
/// Rejects blanks, `.`/`..`, Windows separators and reserved characters,
/// trailing dots/spaces, and reserved device names (including `con.md`).
pub fn validate_project_name(name: &str) -> Result<String, String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("Enter a project name.".to_string());
    }
    if trimmed == "." || trimmed == ".." {
        return Err("Choose a real folder name.".to_string());
    }
    if trimmed.chars().any(char::is_control) {
        return Err("Names can't contain control characters.".to_string());
    }
    if trimmed
        .chars()
        .any(|ch| matches!(ch, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
    {
        return Err("Names can't contain \\ / : * ? \" < > |.".to_string());
    }
    if trimmed.ends_with('.') || trimmed.ends_with(' ') {
        return Err("Names can't end with a dot or space.".to_string());
    }

    let stem = trimmed.split('.').next().unwrap_or(trimmed).to_ascii_uppercase();
    const RESERVED: &[&str] = &[
        "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7",
        "COM8", "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
    ];
    if RESERVED.contains(&stem.as_str()) {
        return Err(format!("\"{trimmed}\" is a reserved Windows name."));
    }

    Ok(trimmed.to_string())
}

/// Resolve and validate the target folder for a new project.
pub fn new_project_path(parent: &Path, name: &str) -> Result<PathBuf, String> {
    let name = validate_project_name(name)?;
    let target = parent.join(&name);
    if target.exists() {
        return Err(format!("\"{name}\" already exists in that folder."));
    }
    Ok(target)
}

/// Create an empty project folder and return its path.
pub fn create_project_dir(parent: &Path, name: &str) -> Result<PathBuf, String> {
    let target = new_project_path(parent, name)?;
    fs::create_dir(&target).map_err(|error| format!("Could not create the folder: {error}"))?;
    Ok(target)
}

/// Format the last-opened timestamp for the switcher row.
pub fn format_last_opened(now: i64, opened: i64) -> String {
    use chrono::{Local, TimeZone};

    if opened <= 0 {
        return "Not opened yet".to_string();
    }

    let seconds = (now - opened).max(0);
    if seconds < 60 {
        return "Just now".to_string();
    }
    if seconds < 3_600 {
        return format!("{} min ago", (seconds / 60).max(1));
    }
    if seconds < 86_400 {
        return format!("{} h ago", (seconds / 3_600).max(1));
    }
    if seconds < 172_800 {
        return "Yesterday".to_string();
    }
    if seconds < 604_800 {
        return format!("{} days ago", seconds / 86_400);
    }

    let Some(stamp) = Local.timestamp_opt(opened, 0).single() else {
        return "Not opened yet".to_string();
    };
    let now_stamp = Local.timestamp_opt(now, 0).single();
    if now_stamp
        .map(|value| value.format("%Y").to_string() == stamp.format("%Y").to_string())
        .unwrap_or(false)
    {
        stamp.format("%b %-d").to_string()
    } else {
        stamp.format("%b %-d, %Y").to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(path: &str, name: &str, last_opened: i64) -> ProjectEntry {
        ProjectEntry {
            path: path.to_string(),
            name: name.to_string(),
            last_opened,
            last_note: None,
        }
    }

    #[test]
    fn seeds_projects_from_legacy_recent_vaults() {
        let recent = vec![
            r"C:\Vaults\Notes".to_string(),
            "  ".to_string(),
            r"D:\Writing\Novel".to_string(),
            r"C:\Vaults\Notes".to_string(),
        ];
        let seeded = seed_from_recent(&recent);

        assert_eq!(seeded.len(), 2);
        assert_eq!(seeded[0].name, "Notes");
        assert_eq!(seeded[1].name, "Novel");
        assert!(seeded.iter().all(|project| project.last_opened == 0));
        assert!(seeded.iter().all(|project| project.last_note.is_none()));
    }

    #[test]
    fn dedupes_windows_paths_case_insensitively() {
        let seeded = seed_from_recent(&[
            r"C:\Vaults\Notes".to_string(),
            r"c:\vaults\notes\".to_string(),
        ]);
        let expected = if cfg!(target_os = "windows") { 1 } else { 2 };
        assert_eq!(seeded.len(), expected);
    }

    #[test]
    fn touch_moves_project_to_front_and_records_time() {
        let mut projects = vec![entry(r"C:\A", "A", 10), entry(r"C:\B", "B", 20)];

        assert!(!touch_project(&mut projects, r"c:\a\", 50));
        assert_eq!(projects.len(), 2);
        assert_eq!(projects[0].path, r"c:\a\");
        assert_eq!(projects[0].name, "A");
        assert_eq!(projects[0].last_opened, 50);

        assert!(touch_project(&mut projects, r"C:\C", 60));
        assert_eq!(projects.len(), 3);
        assert_eq!(projects[0].name, "C");
        assert_eq!(projects[0].last_opened, 60);
    }

    #[test]
    fn touch_keeps_custom_name_and_last_note() {
        let mut projects = vec![entry(r"C:\A", "My Project", 10)];
        set_last_note(&mut projects, r"C:\A", Some(r"C:\A\Welcome.md"));
        touch_project(&mut projects, r"C:\A", 30);

        assert_eq!(projects[0].name, "My Project");
        assert_eq!(
            projects[0].last_note.as_deref(),
            Some(r"C:\A\Welcome.md")
        );
    }

    #[test]
    fn rename_changes_label_only() {
        let mut projects = vec![entry(r"C:\A", "A", 10)];

        assert!(rename_project(&mut projects, r"C:\A", "  Renamed  "));
        assert_eq!(projects[0].name, "Renamed");
        assert_eq!(projects[0].path, r"C:\A");
        assert!(!rename_project(&mut projects, r"C:\A", "   "));
        assert_eq!(projects[0].name, "Renamed");
        assert!(!rename_project(&mut projects, r"C:\Missing", "Nope"));
    }

    #[test]
    fn remove_project_is_path_aware() {
        let mut projects = vec![entry(r"C:\A", "A", 10), entry(r"C:\B", "B", 20)];

        assert!(remove_project(&mut projects, r"c:\a"));
        assert_eq!(projects.len(), 1);
        assert_eq!(projects[0].path, r"C:\B");
        assert!(!remove_project(&mut projects, r"C:\A"));
    }

    #[test]
    fn sorts_by_recency_then_name() {
        let mut projects = vec![
            entry(r"C:\Old", "Old", 5),
            entry(r"C:\B", "Beta", 30),
            entry(r"C:\A", "Alpha", 30),
        ];
        sort_by_recency(&mut projects);

        let names: Vec<&str> = projects.iter().map(|project| project.name.as_str()).collect();
        assert_eq!(names, vec!["Alpha", "Beta", "Old"]);
    }

    #[test]
    fn validates_project_names() {
        assert_eq!(validate_project_name("  Notes  ").unwrap(), "Notes");
        assert!(validate_project_name("").is_err());
        assert!(validate_project_name("   ").is_err());
        assert!(validate_project_name(".").is_err());
        assert!(validate_project_name("..").is_err());
        assert!(validate_project_name("a/b").is_err());
        assert!(validate_project_name("a\\b").is_err());
        assert!(validate_project_name("a:b").is_err());
        assert!(validate_project_name("what?").is_err());
        assert!(validate_project_name("trailing.").is_err());
        assert_eq!(validate_project_name("trailing ").unwrap(), "trailing");
        assert!(validate_project_name("CON").is_err());
        assert!(validate_project_name("con.md").is_err());
        assert!(validate_project_name("LPT9").is_err());
        assert!(validate_project_name("Console").is_ok());
    }

    #[test]
    fn new_project_path_rejects_existing_folder() {
        let root = std::env::temp_dir().join(format!(
            "workspace-project-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|value| value.as_nanos())
                .unwrap_or(0)
        ));
        fs::create_dir_all(&root).expect("temp folder");

        let target = new_project_path(&root, "Fresh").expect("valid name");
        assert_eq!(target, root.join("Fresh"));

        fs::create_dir(root.join("Existing")).expect("existing folder");
        assert!(new_project_path(&root, "Existing").is_err());

        let created = create_project_dir(&root, "Created").expect("create project");
        assert!(created.is_dir());

        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn formats_last_opened_times() {
        let now = 1_700_000_000_i64;

        assert_eq!(format_last_opened(now, 0), "Not opened yet");
        assert_eq!(format_last_opened(now, now + 30), "Just now");
        assert_eq!(format_last_opened(now, now - 5), "Just now");
        assert_eq!(format_last_opened(now, now - 300), "5 min ago");
        assert_eq!(format_last_opened(now, now - 7_200), "2 h ago");
        assert_eq!(format_last_opened(now, now - 90_000), "Yesterday");
        assert_eq!(format_last_opened(now, now - 259_200), "3 days ago");

        let dated = format_last_opened(now, now - 40 * 86_400);
        assert!(!dated.contains("ago"));
        assert!(!dated.is_empty());
    }

    #[test]
    fn note_label_uses_file_name() {
        assert_eq!(note_label(r"C:\Vaults\Notes\Welcome.md"), "Welcome.md");
        assert_eq!(note_label(""), "");
    }
}

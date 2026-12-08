use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Frontmatter {
    pub title: Option<String>,
    pub aliases: Option<Vec<String>>,
    pub tags: Option<Vec<String>>,
    #[serde(flatten)]
    pub extra: std::collections::HashMap<String, serde_yaml::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Note {
    pub path: String,
    pub rel_path: String,
    pub name: String,
    pub content: String,
    pub modified: Option<i64>,
    pub created: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchHit {
    pub line_number: usize,
    pub start: usize,
    pub end: usize,
    pub snippet: String,
    pub highlight_start: usize,
    pub highlight_end: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchGroup {
    pub path: String,
    pub name: String,
    pub score: f64,
    pub hits: Vec<SearchHit>,
}

/// One entry in the persisted project switcher list.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProjectEntry {
    pub path: String,
    /// Display label stored in settings. Renaming never touches the folder.
    pub name: String,
    /// Unix seconds of the last open; `0` means migrated/unknown.
    pub last_opened: i64,
    /// Last note opened inside this project, if any.
    pub last_note: Option<String>,
}

impl Default for ProjectEntry {
    fn default() -> Self {
        Self {
            path: String::new(),
            name: String::new(),
            last_opened: 0,
            last_note: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SettingsData {
    pub theme: String,
    pub default_view: String,
    pub hotkeys: std::collections::HashMap<String, String>,

    // Persisted workspace state (all optional for backward compatibility).
    pub last_vault: Option<String>,
    pub last_note: Option<String>,
    /// Legacy list, read once to seed `projects` and never written again.
    #[serde(default, skip_serializing)]
    pub recent_vaults: Vec<String>,
    pub projects: Vec<ProjectEntry>,
    pub sidebar_visible: bool,
    pub right_panel_visible: bool,
    pub sidebar_width: f32,
    pub right_width: f32,
    pub editor_font_size: f32,
    pub autosave: bool,
    pub last_sidebar_tab: i32,
}

/// Map a persisted theme name to the Slint mode integer.
/// Unknown or legacy values fall back to dark.
pub fn theme_mode(name: &str) -> i32 {
    match name.trim().to_ascii_lowercase().as_str() {
        "light" => 1,
        "slate" => 2,
        "odysseus" => 3,
        _ => 0,
    }
}

/// Map a Slint mode integer to the persisted theme name.
pub fn theme_name(mode: i32) -> &'static str {
    match mode {
        1 => "light",
        2 => "slate",
        3 => "odysseus",
        _ => "dark",
    }
}

impl Default for SettingsData {
    fn default() -> Self {
        Self {
            theme: "dark".to_string(),
            default_view: "doc".to_string(),
            hotkeys: std::collections::HashMap::new(),
            last_vault: None,
            last_note: None,
            recent_vaults: Vec::new(),
            projects: Vec::new(),
            sidebar_visible: true,
            right_panel_visible: true,
            sidebar_width: 266.0,
            right_width: 292.0,
            editor_font_size: 14.0,
            autosave: true,
            last_sidebar_tab: 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_names_round_trip() {
        for (name, mode) in [("dark", 0), ("light", 1), ("slate", 2), ("odysseus", 3)] {
            assert_eq!(theme_mode(name), mode, "name {name} should map to {mode}");
            assert_eq!(theme_name(mode), name, "mode {mode} should map to {name}");
        }
    }

    #[test]
    fn unknown_theme_names_fall_back_to_dark() {
        assert_eq!(theme_mode("system"), 0);
        assert_eq!(theme_mode(""), 0);
        assert_eq!(theme_name(7), "dark");
        assert_eq!(theme_mode(" SLATE "), 2);
    }
}

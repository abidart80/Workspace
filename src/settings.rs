use crate::models::SettingsData;
use crate::projects;
use std::fs;
use std::path::PathBuf;

/// Return the application config directory (e.g. %APPDATA%\Workspace).
pub fn config_dir() -> Option<PathBuf> {
    let base = if cfg!(target_os = "windows") {
        std::env::var("APPDATA").ok().map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        std::env::var("HOME")
            .ok()
            .map(|h| PathBuf::from(h).join("Library").join("Application Support"))
    } else {
        std::env::var("XDG_CONFIG_HOME")
            .ok()
            .map(PathBuf::from)
            .or_else(|| std::env::var("HOME").ok().map(|h| PathBuf::from(h).join(".config")))
    }?;

    Some(base.join("Workspace"))
}

fn settings_path() -> Option<PathBuf> {
    config_dir().map(|d| d.join("settings.json"))
}

/// Load persisted settings, falling back to defaults.
pub fn load_settings() -> SettingsData {
    if let Some(path) = settings_path() {
        if let Ok(raw) = fs::read_to_string(&path) {
            if let Ok(settings) = parse_settings(&raw) {
                return settings;
            }
        }
    }
    SettingsData::default()
}

fn parse_settings(raw: &str) -> Result<SettingsData, serde_json::Error> {
    // Tolerate a UTF-8 BOM from editors and PowerShell that prepend one.
    let mut settings: SettingsData =
        serde_json::from_str(raw.trim_start_matches('\u{feff}'))?;
    migrate(&mut settings);
    Ok(settings)
}

/// Seed the project switcher from the legacy `recent_vaults` field.
///
/// Runs only when no project list exists yet, so a user who removed a project
/// does not get it resurrected from the old field on the next launch.
fn migrate(settings: &mut SettingsData) {
    if settings.projects.is_empty() {
        settings.projects = projects::seed_from_recent(&settings.recent_vaults);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_settings_with_a_bom() {
        let raw = format!("\u{feff}{}", serde_json::to_string(&SettingsData::default()).unwrap());
        let parsed = parse_settings(&raw).expect("BOM should not break settings");
        assert_eq!(parsed.theme, "dark");
        assert!(parsed.autosave);
        assert!(parsed.projects.is_empty());
    }

    #[test]
    fn fills_missing_legacy_fields() {
        let parsed = parse_settings(r#"{ "theme": "light", "hotkeys": {} }"#).unwrap();
        assert_eq!(parsed.theme, "light");
        assert!(parsed.sidebar_visible);
        assert_eq!(parsed.last_sidebar_tab, 0);
        assert!(parsed.projects.is_empty());
    }

    #[test]
    fn migrates_legacy_recent_vaults_into_projects() {
        let parsed = parse_settings(
            r#"{
                "theme": "dark",
                "recent_vaults": ["C:\\Vaults\\Notes", "C:\\Vaults\\Notes", "D:\\Writing\\Novel"]
            }"#,
        )
        .unwrap();

        assert_eq!(parsed.projects.len(), 2);
        assert_eq!(parsed.projects[0].name, "Notes");
        assert_eq!(parsed.projects[1].name, "Novel");
        assert_eq!(parsed.projects[0].last_opened, 0);
        assert!(parsed.projects[0].last_note.is_none());
    }

    #[test]
    fn keeps_existing_projects_over_legacy_field() {
        let parsed = parse_settings(
            r#"{
                "theme": "dark",
                "recent_vaults": ["C:\\Old\\Legacy"],
                "projects": [{ "path": "C:\\New\\Current", "name": "Current" }]
            }"#,
        )
        .unwrap();

        assert_eq!(parsed.projects.len(), 1);
        assert_eq!(parsed.projects[0].path, r"C:\New\Current");
        assert_eq!(parsed.projects[0].last_opened, 0);
    }

    #[test]
    fn persists_projects_without_the_legacy_field() {
        let mut settings = SettingsData::default();
        settings.projects.push(crate::models::ProjectEntry {
            path: r"C:\Vaults\Notes".to_string(),
            name: "Notes".to_string(),
            last_opened: 1_700_000_000,
            last_note: Some(r"C:\Vaults\Notes\Welcome.md".to_string()),
        });
        settings.recent_vaults.push(r"C:\Legacy".to_string());

        let raw = serde_json::to_string(&settings).unwrap();
        assert!(!raw.contains("recent_vaults"));

        let parsed = parse_settings(&raw).unwrap();
        assert_eq!(parsed.projects, settings.projects);
        assert!(parsed.recent_vaults.is_empty());
    }
}

/// Persist settings to disk.
pub fn save_settings(settings: &SettingsData) -> Result<(), String> {
    let path = settings_path().ok_or_else(|| "No config directory available".to_string())?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let raw = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    fs::write(path, raw).map_err(|e| e.to_string())
}

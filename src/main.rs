#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod file_ops;
mod markdown;
mod models;
mod projects;
mod search;
mod search_eval;
mod settings;
mod version;

use models::{Note, SettingsData};
use slint::{ComponentHandle, ModelRc, Timer, TimerMode, VecModel};
use std::cell::RefCell;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

slint::include_modules!();

#[derive(Clone, Copy)]
struct CommandDef {
    id: &'static str,
    title: &'static str,
    subtitle: &'static str,
    icon: i32,
}

const COMMANDS: &[CommandDef] = &[
    CommandDef {
        id: "new-note",
        title: "New note",
        subtitle: "Create a note in the current vault",
        icon: 35,
    },
    CommandDef {
        id: "save",
        title: "Save note",
        subtitle: "Write the current note to disk",
        icon: 20,
    },
    CommandDef {
        id: "search",
        title: "Search vault",
        subtitle: "Full-text search across every note",
        icon: 11,
    },
    CommandDef {
        id: "open-vault",
        title: "Open vault…",
        subtitle: "Choose a folder of Markdown files",
        icon: 9,
    },
    CommandDef {
        id: "projects",
        title: "Switch project",
        subtitle: "Open the project manager",
        icon: 9,
    },
    CommandDef {
        id: "close-vault",
        title: "Close vault",
        subtitle: "Return to the welcome screen",
        icon: 7,
    },
    CommandDef {
        id: "toggle-sidebar",
        title: "Toggle sidebar",
        subtitle: "Show or hide the file list",
        icon: 0,
    },
    CommandDef {
        id: "toggle-inspector",
        title: "Toggle inspector",
        subtitle: "Show or hide outline, links and info",
        icon: 1,
    },
    CommandDef {
        id: "toggle-preview",
        title: "Toggle preview",
        subtitle: "Switch between editing and reading",
        icon: 21,
    },
    CommandDef {
        id: "toggle-theme",
        title: "Cycle theme",
        subtitle: "Dark, light, Minimal Dark Slate and Odysseus Slate",
        icon: 2,
    },
    CommandDef {
        id: "refresh",
        title: "Refresh vault",
        subtitle: "Rescan notes, tags and links",
        icon: 19,
    },
    CommandDef {
        id: "delete",
        title: "Move note to trash",
        subtitle: "The note can be restored later",
        icon: 14,
    },
    CommandDef {
        id: "settings",
        title: "Open settings",
        subtitle: "Appearance, editor and shortcuts",
        icon: 15,
    },
    CommandDef {
        id: "open-config",
        title: "Open config folder",
        subtitle: "Reveal settings and backups on disk",
        icon: 33,
    },
];

struct AppState {
    vault: Option<PathBuf>,
    notes: Vec<Note>,
    tags: Vec<(String, usize)>,
    active: Option<String>,
    settings: SettingsData,
    filter: String,
    active_tag: String,
    dirty: bool,
    palette_query: String,
}

impl AppState {
    fn new(settings: SettingsData) -> Self {
        Self {
            vault: None,
            notes: Vec::new(),
            tags: Vec::new(),
            active: None,
            settings,
            filter: String::new(),
            active_tag: String::new(),
            dirty: false,
            palette_query: String::new(),
        }
    }
}

// ---------------------------------------------------------------------------
// Small formatting helpers
// ---------------------------------------------------------------------------

fn model<T: Clone + 'static>(items: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(items))
}

fn parent_folder(rel: &str) -> String {
    match rel.rsplit_once('/') {
        Some((folder, _)) if !folder.is_empty() => folder.to_string(),
        _ => String::new(),
    }
}

fn folder_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string_lossy().to_string())
}

fn group_number(value: usize) -> String {
    let digits = value.to_string();
    let length = digits.len();
    let mut out = String::with_capacity(length + length / 3);
    for (index, ch) in digits.chars().enumerate() {
        if index > 0 && (length - index) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

fn now_timestamp() -> i64 {
    chrono::Local::now().timestamp()
}

fn format_modified(timestamp: Option<i64>) -> String {
    use chrono::{Local, TimeZone};

    let Some(timestamp) = timestamp else {
        return String::new();
    };
    let Some(stamp) = Local.timestamp_opt(timestamp, 0).single() else {
        return String::new();
    };
    let seconds = (Local::now() - stamp).num_seconds().max(0);

    if seconds < 60 {
        "just now".to_string()
    } else if seconds < 3_600 {
        format!("{}m ago", seconds / 60)
    } else if seconds < 86_400 {
        format!("{}h ago", seconds / 3_600)
    } else if seconds < 172_800 {
        "yesterday".to_string()
    } else if seconds < 604_800 {
        stamp.format("%A").to_string()
    } else if stamp.format("%Y").to_string() == Local::now().format("%Y").to_string() {
        stamp.format("%b %-d").to_string()
    } else {
        stamp.format("%b %-d, %Y").to_string()
    }
}

fn truncate(text: &str, max_chars: usize) -> String {
    let clean = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if clean.chars().count() <= max_chars {
        return clean;
    }
    let mut out: String = clean.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}

fn first_line(content: &str) -> String {
    let (_, body) = markdown::parse_frontmatter(content);
    for line in body.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("```") {
            continue;
        }
        let cleaned = trimmed
            .trim_start_matches('#')
            .trim_start_matches('>')
            .trim_start_matches('-')
            .trim_start_matches('*')
            .trim_end_matches('#')
            .trim();
        if !cleaned.is_empty() {
            return truncate(cleaned, 110);
        }
    }
    String::new()
}

fn count_stats(content: &str) -> (usize, usize) {
    let words = content.split_whitespace().count();
    let chars = content.chars().count();
    (words, chars)
}

fn percent_decode(input: &str) -> String {
    fn hex(byte: u8) -> Option<u8> {
        match byte {
            b'0'..=b'9' => Some(byte - b'0'),
            b'a'..=b'f' => Some(byte - b'a' + 10),
            b'A'..=b'F' => Some(byte - b'A' + 10),
            _ => None,
        }
    }

    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            if let (Some(high), Some(low)) = (hex(bytes[index + 1]), hex(bytes[index + 2])) {
                out.push(high * 16 + low);
                index += 3;
                continue;
            }
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

// ---------------------------------------------------------------------------
// Note / tag / link projections
// ---------------------------------------------------------------------------

fn note_view(note: &Note) -> NoteView {
    NoteView {
        name: note.name.clone().into(),
        path: note.path.clone().into(),
        rel_path: note.rel_path.clone().into(),
        folder: parent_folder(&note.rel_path).into(),
        modified: format_modified(note.modified).into(),
    }
}

fn note_tags(note: &Note) -> Vec<String> {
    let mut tags = markdown::parse_tags(&note.content);
    if let (Some(frontmatter), _) = markdown::parse_frontmatter(&note.content) {
        if let Some(values) = frontmatter.tags {
            for tag in values {
                if !tags.iter().any(|existing| existing.eq_ignore_ascii_case(&tag)) {
                    tags.push(tag);
                }
            }
        }
    }
    tags
}

fn collect_tag_counts(notes: &[Note]) -> Vec<(String, usize)> {
    use std::collections::HashMap;

    let mut counts: HashMap<String, usize> = HashMap::new();
    for note in notes {
        let unique: HashSet<String> = note_tags(note).into_iter().collect();
        for tag in unique {
            *counts.entry(tag).or_insert(0) += 1;
        }
    }

    let mut rows: Vec<(String, usize)> = counts.into_iter().collect();
    rows.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    rows
}

fn build_tag_views(tags: &[(String, usize)]) -> Vec<TagView> {
    tags.iter()
        .map(|(name, count)| TagView {
            name: name.clone().into(),
            count_text: count.to_string().into(),
        })
        .collect()
}

fn build_blocks(content: &str) -> Vec<BlockView> {
    markdown::parse_blocks(content)
        .into_iter()
        .map(|block| {
            let styled_markdown = markdown::inline_markdown(&block.text);
            let styled = slint::StyledText::from_markdown(&styled_markdown).unwrap_or_default();
            BlockView {
                kind: block.kind,
                text: block.text.into(),
                level: block.level,
                styled,
            }
        })
        .collect()
}

fn build_headings(content: &str) -> Vec<HeadingView> {
    markdown::parse_headings_with_lines(content)
        .into_iter()
        .map(|(level, text, line)| HeadingView {
            level: level as i32,
            text: text.into(),
            line: line as i32,
        })
        .collect()
}

fn build_properties(content: &str) -> Vec<PropertyView> {
    markdown::parse_properties(content)
        .into_iter()
        .map(|(key, value)| PropertyView {
            key: key.into(),
            value: value.into(),
        })
        .collect()
}

fn wiki_target_matches(note: &Note, target: &str) -> bool {
    if target.is_empty() {
        return false;
    }
    let rel_without_ext = note.rel_path.trim_end_matches(".md");
    if note.name.eq_ignore_ascii_case(target)
        || note.rel_path.eq_ignore_ascii_case(target)
        || rel_without_ext.eq_ignore_ascii_case(target)
    {
        return true;
    }
    if let (Some(frontmatter), _) = markdown::parse_frontmatter(&note.content) {
        if let Some(title) = frontmatter.title {
            return title.eq_ignore_ascii_case(target);
        }
    }
    false
}

fn backlink_snippet(note: &Note, target: &str) -> String {
    for line in note.content.lines() {
        if line.to_lowercase().contains(&format!("[[{}", target.to_lowercase())) {
            return truncate(line, 120);
        }
    }
    first_line(&note.content)
}

fn build_backlinks(notes: &[Note], current: &Note) -> Vec<LinkView> {
    notes
        .iter()
        .filter(|note| note.path != current.path)
        .filter_map(|note| {
            let linked = markdown::parse_wiki_links(&note.content)
                .into_iter()
                .any(|link| wiki_target_matches(current, &link.target));
            if !linked {
                return None;
            }
            Some(LinkView {
                name: note.name.clone().into(),
                path: note.path.clone().into(),
                snippet: backlink_snippet(note, &current.name).into(),
            })
        })
        .collect()
}

fn build_search_views(state: &AppState) -> Vec<SearchView> {
    let query = state.filter.trim();
    let tag_filter = state.active_tag.trim();

    if query.is_empty() {
        let mut views = Vec::new();
        for note in &state.notes {
            if !tag_filter.is_empty()
                && !note_tags(note)
                    .iter()
                    .any(|tag| tag.eq_ignore_ascii_case(tag_filter))
            {
                continue;
            }
            views.push(SearchView {
                name: note.name.clone().into(),
                path: note.path.clone().into(),
                folder: parent_folder(&note.rel_path).into(),
                snippet: first_line(&note.content).into(),
            });
            if views.len() >= 90 {
                break;
            }
        }
        return views;
    }

    let options = search_eval::SearchOptions::default();
    let mut results = search_eval::run_search(query, &state.notes, &options);
    let tag_paths: Option<HashSet<String>> = if tag_filter.is_empty() {
        None
    } else {
        Some(
            state
                .notes
                .iter()
                .filter(|note| {
                    note_tags(note)
                        .iter()
                        .any(|tag| tag.eq_ignore_ascii_case(tag_filter))
                })
                .map(|note| note.path.clone())
                .collect(),
        )
    };

    results.retain(|group| tag_paths.as_ref().map_or(true, |paths| paths.contains(&group.path)));

    results
        .into_iter()
        .take(90)
        .map(|group| {
            let note = state.notes.iter().find(|note| note.path == group.path);
            let folder = note
                .map(|note| parent_folder(&note.rel_path))
                .unwrap_or_default();
            let snippet = group
                .hits
                .first()
                .map(|hit| truncate(&hit.snippet, 120))
                .filter(|snippet| !snippet.is_empty())
                .or_else(|| note.map(|note| first_line(&note.content)))
                .unwrap_or_default();
            SearchView {
                name: group.name.into(),
                path: group.path.into(),
                folder: folder.into(),
                snippet: snippet.into(),
            }
        })
        .collect()
}

fn build_note_views(state: &AppState) -> Vec<NoteView> {
    let query = state.filter.trim().to_lowercase();
    let tag_filter = state.active_tag.trim();

    let mut notes: Vec<&Note> = state
        .notes
        .iter()
        .filter(|note| {
            if !tag_filter.is_empty()
                && !note_tags(note)
                    .iter()
                    .any(|tag| tag.eq_ignore_ascii_case(tag_filter))
            {
                return false;
            }
            if query.is_empty() {
                return true;
            }
            note.name.to_lowercase().contains(&query)
                || note.rel_path.to_lowercase().contains(&query)
        })
        .collect();

    notes.sort_by(|a, b| {
        a.rel_path
            .to_lowercase()
            .cmp(&b.rel_path.to_lowercase())
            .then_with(|| a.name.cmp(&b.name))
    });

    notes.into_iter().map(note_view).collect()
}

fn build_trash_views(vault: Option<&Path>) -> Vec<TrashView> {
    let Some(vault) = vault else {
        return Vec::new();
    };
    file_ops::list_trash(vault)
        .into_iter()
        .map(|note| {
            let file_name = Path::new(&note.path)
                .file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_else(|| note.name.clone());
            let original = file_name
                .splitn(3, '-')
                .nth(2)
                .unwrap_or(&file_name)
                .to_string();
            let when = format_modified(note.modified);
            TrashView {
                name: original.into(),
                path: note.path.into(),
                when: if when.is_empty() {
                    "Removed".into()
                } else {
                    format!("Removed {when}").into()
                },
            }
        })
        .collect()
}

fn build_recent_views(settings: &SettingsData) -> Vec<VaultView> {
    settings
        .projects
        .iter()
        .filter(|project| Path::new(&project.path).is_dir())
        .take(8)
        .map(|project| VaultView {
            name: project.name.clone().into(),
            path: project.path.clone().into(),
        })
        .collect()
}

fn remember_vault(settings: &mut SettingsData, vault: &Path) {
    let value = vault.to_string_lossy().to_string();
    settings.recent_vaults.retain(|entry| entry != &value);
    settings.recent_vaults.insert(0, value.clone());
    settings.recent_vaults.truncate(8);
    projects::touch_project(&mut settings.projects, &value, now_timestamp());
}

/// Keep the active project's remembered note in sync with the editor.
fn remember_project_note(state: &mut AppState, note: Option<&str>) {
    let Some(vault) = state.vault.as_ref() else {
        return;
    };
    let path = vault.to_string_lossy().to_string();
    projects::set_last_note(&mut state.settings.projects, &path, note);
}

fn build_project_views(state: &AppState, query: &str) -> Vec<ProjectView> {
    let needle = query.trim().to_lowercase();
    let active_key = state
        .vault
        .as_ref()
        .map(|vault| projects::path_key(&vault.to_string_lossy()));
    let now = now_timestamp();

    state
        .settings
        .projects
        .iter()
        .filter(|project| {
            needle.is_empty()
                || project.name.to_lowercase().contains(&needle)
                || project.path.to_lowercase().contains(&needle)
        })
        .map(|project| {
            let missing = !Path::new(&project.path).is_dir();
            let active = active_key
                .as_ref()
                .map(|key| key == &projects::path_key(&project.path))
                .unwrap_or(false);
            ProjectView {
                name: project.name.clone().into(),
                path: project.path.clone().into(),
                opened_text: projects::format_last_opened(now, project.last_opened).into(),
                note_text: project
                    .last_note
                    .as_deref()
                    .map(projects::note_label)
                    .unwrap_or_default()
                    .into(),
                active,
                missing,
            }
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Command palette
// ---------------------------------------------------------------------------

fn palette_command_view(command: &CommandDef, index: i32) -> PaletteView {
    PaletteView {
        title: command.title.into(),
        subtitle: command.subtitle.into(),
        path: command.id.into(),
        kind: 0,
        icon: command.icon,
        index,
    }
}

fn build_palette(state: &AppState, query: &str) -> Vec<PaletteView> {
    let needle = query.trim().to_lowercase();
    let matches = |title: &str, subtitle: &str| {
        needle.is_empty()
            || title.to_lowercase().contains(&needle)
            || subtitle.to_lowercase().contains(&needle)
    };

    let mut items: Vec<PaletteView> = Vec::new();

    for command in COMMANDS {
        if matches(command.title, command.subtitle) {
            items.push(palette_command_view(command, items.len() as i32));
        }
    }

    let note_limit = if needle.is_empty() { 14 } else { 18 };
    let mut note_count = 0;
    for note in &state.notes {
        if note_count >= note_limit {
            break;
        }
        if !matches(&note.name, &note.rel_path) {
            continue;
        }
        items.push(PaletteView {
            title: note.name.clone().into(),
            subtitle: note.rel_path.clone().into(),
            path: note.path.clone().into(),
            kind: 1,
            icon: 10,
            index: items.len() as i32,
        });
        note_count += 1;
    }

    let tag_limit = if needle.is_empty() { 6 } else { 10 };
    let mut tag_count = 0;
    for (name, count) in &state.tags {
        if tag_count >= tag_limit {
            break;
        }
        let subtitle = format!("Tag · {count} notes");
        if !matches(name, &subtitle) {
            continue;
        }
        items.push(PaletteView {
            title: format!("#{name}").into(),
            subtitle: subtitle.into(),
            path: name.clone().into(),
            kind: 2,
            icon: 12,
            index: items.len() as i32,
        });
        tag_count += 1;
    }

    items
}

// ---------------------------------------------------------------------------
// UI synchronisation
// ---------------------------------------------------------------------------

fn notify(window: &AppWindow, message: impl Into<slint::SharedString>) {
    window.set_status_message(message.into());
}

fn refresh_vault_header(window: &AppWindow, state: &Rc<RefCell<AppState>>) {
    let snapshot = {
        let state = state.borrow();
        let name = state
            .vault
            .as_ref()
            .map(|vault| {
                let path = vault.to_string_lossy();
                projects::find_project(&state.settings.projects, &path)
                    .map(|project| project.name.clone())
                    .filter(|name| !name.trim().is_empty())
                    .unwrap_or_else(|| folder_name(vault))
            })
            .unwrap_or_default();
        (
            state.vault.is_some(),
            name,
            state
                .vault
                .as_ref()
                .map(|vault| vault.to_string_lossy().to_string())
                .unwrap_or_default(),
        )
    };

    window.set_has_vault(snapshot.0);
    window.set_vault_name(snapshot.1.into());
    window.set_vault_path(snapshot.2.into());
}

fn refresh_models(window: &AppWindow, state: &Rc<RefCell<AppState>>) {
    let projects_query = window.get_projects_query();
    let (notes, tags, trash, recent, projects, count_text) = {
        let state = state.borrow();
        let notes = build_note_views(&state);
        let count_text = notes.len().to_string();
        (
            notes,
            build_tag_views(&state.tags),
            build_trash_views(state.vault.as_deref()),
            build_recent_views(&state.settings),
            build_project_views(&state, projects_query.as_str()),
            count_text,
        )
    };

    window.set_notes(model(notes));
    window.set_tags(model(tags));
    window.set_trash(model(trash));
    window.set_recent_vaults(model(recent));
    window.set_projects(model(projects));
    window.set_note_count_text(count_text.into());
}

fn refresh_projects(window: &AppWindow, state: &Rc<RefCell<AppState>>) {
    let views = {
        let state = state.borrow();
        build_project_views(&state, window.get_projects_query().as_str())
    };
    window.set_projects(model(views));
}

fn refresh_search_results(window: &AppWindow, state: &Rc<RefCell<AppState>>) {
    let results = {
        let state = state.borrow();
        build_search_views(&state)
    };
    window.set_results(model(results));
}

fn sync_active(window: &AppWindow, state: &Rc<RefCell<AppState>>) {
    let active = {
        let state = state.borrow();
        state
            .active
            .as_ref()
            .and_then(|path| {
                state
                    .notes
                    .iter()
                    .find(|note| &note.path == path)
                    .cloned()
            })
    };

    let Some(note) = active else {
        window.set_active_title("".into());
        window.set_active_path("".into());
        window.set_active_rel("".into());
        window.set_active_folder("".into());
        window.set_active_content("".into());
        window.set_modified_text("".into());
        window.set_word_count_text("".into());
        window.set_char_count_text("".into());
        window.set_reading_time_text("".into());
        window.set_links(model(Vec::<LinkView>::new()));
        window.set_headings(model(Vec::<HeadingView>::new()));
        window.set_properties(model(Vec::<PropertyView>::new()));
        window.set_blocks(model(Vec::<BlockView>::new()));
        return;
    };

    let (words, chars) = count_stats(&note.content);
    let links = {
        let state = state.borrow();
        build_backlinks(&state.notes, &note)
    };

    window.set_active_title(note.name.clone().into());
    window.set_active_path(note.path.clone().into());
    window.set_active_rel(note.rel_path.clone().into());
    window.set_active_folder(parent_folder(&note.rel_path).into());
    window.set_active_content(note.content.clone().into());
    window.set_modified_text(format_modified(note.modified).into());
    window.set_word_count_text(format!("{} words", group_number(words)).into());
    window.set_char_count_text(format!("{} chars", group_number(chars)).into());
    window.set_reading_time_text(format!("{} min read", (words / 220).max(1)).into());
    window.set_links(model(links));
    window.set_headings(model(build_headings(&note.content)));
    window.set_properties(model(build_properties(&note.content)));
    window.set_blocks(model(build_blocks(&note.content)));
}

fn refresh_derived(window: &AppWindow, state: &Rc<RefCell<AppState>>) {
    let note = {
        let state = state.borrow();
        state.active.as_ref().and_then(|path| {
            state
                .notes
                .iter()
                .find(|note| &note.path == path)
                .cloned()
        })
    };

    let Some(note) = note else {
        return;
    };

    let (words, chars) = count_stats(&note.content);
    window.set_word_count_text(format!("{} words", group_number(words)).into());
    window.set_char_count_text(format!("{} chars", group_number(chars)).into());
    window.set_reading_time_text(format!("{} min read", (words / 220).max(1)).into());
    window.set_blocks(model(build_blocks(&note.content)));
    window.set_headings(model(build_headings(&note.content)));
    window.set_properties(model(build_properties(&note.content)));
}

fn persist(state: &Rc<RefCell<AppState>>) {
    let settings = state.borrow().settings.clone();
    let _ = settings::save_settings(&settings);
}

fn persist_ui_state(window: &AppWindow, state: &Rc<RefCell<AppState>>) {
    let mut state = state.borrow_mut();
    state.settings.sidebar_visible = window.get_sidebar_visible();
    state.settings.right_panel_visible = window.get_right_visible();
    state.settings.sidebar_width = window.get_sidebar_width();
    state.settings.right_width = window.get_right_width();
    state.settings.editor_font_size = window.get_editor_font_size();
    state.settings.autosave = window.get_autosave();
    state.settings.last_sidebar_tab = window.get_sidebar_tab();
    state.settings.last_note = state.active.clone();
    state.settings.last_vault = state
        .vault
        .as_ref()
        .map(|vault| vault.to_string_lossy().to_string());
    let active = state.active.clone();
    remember_project_note(&mut state, active.as_deref());
    let _ = settings::save_settings(&state.settings);
}

fn apply_ui_settings(window: &AppWindow, settings: &SettingsData) {
    window.set_sidebar_visible(settings.sidebar_visible);
    window.set_right_visible(settings.right_panel_visible);
    window.set_sidebar_width(settings.sidebar_width.clamp(208.0, 430.0));
    window.set_right_width(settings.right_width.clamp(240.0, 390.0));
    window.set_editor_font_size(settings.editor_font_size.clamp(11.0, 20.0));
    window.set_autosave(settings.autosave);
    window.set_sidebar_tab(settings.last_sidebar_tab.clamp(0, 4));
}

// ---------------------------------------------------------------------------
// Vault loading / saving
// ---------------------------------------------------------------------------

fn rescan_vault(window: &AppWindow, state: &Rc<RefCell<AppState>>) {
    let vault = match state.borrow().vault.clone() {
        Some(vault) => vault,
        None => return,
    };

    window.set_loading(true);
    let notes = file_ops::walk_vault(&vault);
    let tags = collect_tag_counts(&notes);

    {
        let mut state = state.borrow_mut();
        state.notes = notes;
        state.tags = tags;
        state.dirty = false;

        let current = state.active.clone();
        let remembered = state.settings.last_note.clone();
        let target = current
            .filter(|path| state.notes.iter().any(|note| &note.path == path))
            .or_else(|| {
                remembered.filter(|path| state.notes.iter().any(|note| &note.path == path))
            })
            .or_else(|| state.notes.first().map(|note| note.path.clone()));
        state.active = target.clone();
        state.settings.last_note = target.clone();
        let vault_key = vault.to_string_lossy().to_string();
        projects::set_last_note(
            &mut state.settings.projects,
            &vault_key,
            target.as_deref(),
        );
    }

    window.set_loading(false);
    refresh_vault_header(window, state);
    refresh_models(window, state);
    refresh_search_results(window, state);
    sync_active(window, state);
    window.set_save_state(0);
    notify(window, "");
    persist(state);
}

fn open_vault_path(window: &AppWindow, state: &Rc<RefCell<AppState>>, folder: PathBuf) {
    let remembered = {
        let state = state.borrow();
        projects::find_project(&state.settings.projects, &folder.to_string_lossy())
            .and_then(|project| project.last_note.clone())
    };

    {
        let mut state = state.borrow_mut();
        state.vault = Some(folder.clone());
        state.notes.clear();
        state.tags.clear();
        state.active = None;
        state.filter.clear();
        state.active_tag.clear();
        state.dirty = false;
        state.settings.last_vault = Some(folder.to_string_lossy().to_string());
        state.settings.last_note = remembered;
        remember_vault(&mut state.settings, &folder);
    }

    window.set_search_query("".into());
    window.set_active_tag("".into());
    rescan_vault(window, state);
}

fn select_note(window: &AppWindow, state: &Rc<RefCell<AppState>>, path: &str) {
    let exists = {
        let state = state.borrow();
        state.notes.iter().any(|note| note.path == path)
    };
    if !exists {
        notify(window, "That note is no longer part of this vault.");
        return;
    }

    if state.borrow().dirty {
        let _ = save_active(window, state);
    }

    {
        let mut state = state.borrow_mut();
        state.active = Some(path.to_string());
        state.dirty = false;
        state.settings.last_note = Some(path.to_string());
        remember_project_note(&mut state, Some(path));
    }

    window.set_save_state(0);
    notify(window, "");
    sync_active(window, state);
    refresh_models(window, state);
    persist(state);
}

fn save_active(window: &AppWindow, state: &Rc<RefCell<AppState>>) -> bool {
    let snapshot = {
        let state = state.borrow();
        match state.active.clone() {
            Some(path) => {
                let content = state
                    .notes
                    .iter()
                    .find(|note| note.path == path)
                    .map(|note| note.content.clone())
                    .unwrap_or_default();
                (path, content, state.vault.clone(), state.dirty)
            }
            None => {
                notify(window, "No note is open.");
                return false;
            }
        }
    };

    let (path, content, vault, dirty) = snapshot;
    if !dirty {
        return true;
    }

    let path_buf = PathBuf::from(&path);
    if let Some(vault) = &vault {
        let rel = path_buf
            .strip_prefix(vault)
            .map(|rel| rel.to_string_lossy().to_string())
            .unwrap_or_default();
        if rel.is_empty() || file_ops::safe_path(vault, &rel).is_none() {
            notify(window, "Refusing to write outside the vault.");
            return false;
        }
        let _ = file_ops::backup_file(vault, &path_buf);
    }

    window.set_save_state(2);
    match file_ops::save_note(&path_buf, &content) {
        Ok(()) => {
            let timestamp = now_timestamp();
            {
                let mut state = state.borrow_mut();
                state.dirty = false;
                if let Some(note) = state.notes.iter_mut().find(|note| note.path == path) {
                    note.content = content;
                    note.modified = Some(timestamp);
                }
            }
            window.set_save_state(0);
            window.set_modified_text(format_modified(Some(timestamp)).into());
            notify(window, "");
            refresh_models(window, state);
            true
        }
        Err(error) => {
            window.set_save_state(1);
            notify(window, format!("Save failed: {error}"));
            false
        }
    }
}

fn create_note(window: &AppWindow, state: &Rc<RefCell<AppState>>) {
    let Some(vault) = state.borrow().vault.clone() else {
        notify(window, "Open a vault first.");
        return;
    };

    let mut index = 1;
    let path = loop {
        let candidate = vault.join(format!("Untitled {index}.md"));
        if !candidate.exists() {
            break candidate;
        }
        index += 1;
    };

    if let Err(error) = file_ops::save_note(&path, "") {
        notify(window, format!("Could not create note: {error}"));
        return;
    }

    {
        let mut state = state.borrow_mut();
        state.active = Some(path.to_string_lossy().to_string());
        state.settings.last_note = state.active.clone();
        state.filter.clear();
        state.active_tag.clear();
    }

    window.set_search_query("".into());
    window.set_active_tag("".into());
    rescan_vault(window, state);
}

fn close_vault(window: &AppWindow, state: &Rc<RefCell<AppState>>) {
    {
        let mut state = state.borrow_mut();
        state.vault = None;
        state.notes.clear();
        state.tags.clear();
        state.active = None;
        state.filter.clear();
        state.active_tag.clear();
        state.dirty = false;
        state.settings.last_vault = None;
        state.settings.last_note = None;
    }

    window.set_search_query("".into());
    window.set_active_tag("".into());
    window.set_save_state(0);
    refresh_vault_header(window, state);
    refresh_models(window, state);
    refresh_search_results(window, state);
    sync_active(window, state);
    notify(window, "");
    persist(state);
}

fn delete_active(window: &AppWindow, state: &Rc<RefCell<AppState>>) {
    let Some(vault) = state.borrow().vault.clone() else {
        notify(window, "Open a vault first.");
        return;
    };
    let Some(path) = state.borrow().active.clone() else {
        notify(window, "No note is open.");
        return;
    };

    let source = PathBuf::from(&path);
    let trash_dir = vault.join(".workspace").join("trash");
    if let Err(error) = std::fs::create_dir_all(&trash_dir) {
        notify(window, format!("Could not create trash folder: {error}"));
        return;
    }

    let file_name = source
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| "note.md".to_string());
    let timestamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let destination = trash_dir.join(format!("{timestamp}-{file_name}"));

    match std::fs::rename(&source, &destination) {
        Ok(()) => {
            {
                let mut state = state.borrow_mut();
                state.notes.retain(|note| note.path != path);
                state.active = None;
                state.settings.last_note = None;
                state.dirty = false;
            }
            rescan_vault(window, state);
            notify(window, format!("Moved {file_name} to trash."));
        }
        Err(error) => notify(window, format!("Could not move note to trash: {error}")),
    }
}

fn restore_trashed(window: &AppWindow, state: &Rc<RefCell<AppState>>, path: &str) {
    let Some(vault) = state.borrow().vault.clone() else {
        notify(window, "Open a vault first.");
        return;
    };

    match file_ops::restore_trash(&vault, Path::new(path)) {
        Ok(destination) => {
            rescan_vault(window, state);
            notify(
                window,
                format!("Restored {}.", folder_name(&destination)),
            );
        }
        Err(error) => notify(window, format!("Restore failed: {error}")),
    }
}

fn empty_trash(window: &AppWindow, state: &Rc<RefCell<AppState>>) {
    let Some(vault) = state.borrow().vault.clone() else {
        notify(window, "Open a vault first.");
        return;
    };

    match file_ops::empty_trash(&vault) {
        Ok(removed) => {
            refresh_models(window, state);
            if removed == 0 {
                notify(window, "Trash was already empty.");
            } else {
                notify(window, format!("Permanently removed {removed} item(s)."));
            }
        }
        Err(error) => notify(window, format!("Could not empty trash: {error}")),
    }
}

fn refresh_vault(window: &AppWindow, state: &Rc<RefCell<AppState>>) {
    if state.borrow().vault.is_none() {
        return;
    }
    if state.borrow().dirty {
        let _ = save_active(window, state);
    }
    {
        let mut state = state.borrow_mut();
        state.settings.last_note = state.active.clone();
    }
    rescan_vault(window, state);
    notify(window, "Vault refreshed.");
}

// ---------------------------------------------------------------------------
// Wiki links
// ---------------------------------------------------------------------------

fn scroll_to_anchor(window: &AppWindow, state: &Rc<RefCell<AppState>>, anchor: &str) {
    let target = anchor.trim().trim_start_matches('#').to_lowercase();
    if target.is_empty() {
        return;
    }

    let line = {
        let state = state.borrow();
        state.active.as_ref().and_then(|path| {
            state.notes.iter().find(|note| &note.path == path).and_then(|note| {
                markdown::parse_headings_with_lines(&note.content)
                    .into_iter()
                    .find(|(_, text, _)| text.to_lowercase() == target)
                    .map(|(_, _, line)| line as i32)
            })
        })
    };

    if let Some(line) = line {
        window.set_editor_scroll_line(line);
    }
}

fn open_wiki_link(window: &AppWindow, state: &Rc<RefCell<AppState>>, raw: &str) {
    let raw = raw.strip_prefix("wiki:").unwrap_or(raw);
    let decoded = percent_decode(raw);
    let (note_part, anchor) = match decoded.split_once('#') {
        Some((note, anchor)) => (note.trim(), Some(anchor)),
        None => (decoded.trim(), None),
    };

    if note_part.is_empty() {
        if let Some(anchor) = anchor {
            scroll_to_anchor(window, state, anchor);
        }
        return;
    }

    let found = {
        let state = state.borrow();
        state
            .notes
            .iter()
            .find(|note| wiki_target_matches(note, note_part))
            .map(|note| note.path.clone())
    };

    match found {
        Some(path) => {
            select_note(window, state, &path);
            if let Some(anchor) = anchor {
                scroll_to_anchor(window, state, anchor);
            }
        }
        None => notify(window, format!("No note named “{note_part}” in this vault.")),
    }
}

// ---------------------------------------------------------------------------
// Commands
// ---------------------------------------------------------------------------

fn open_config_folder(window: &AppWindow) {
    let Some(directory) = settings::config_dir() else {
        notify(window, "No config directory is available.");
        return;
    };
    let _ = std::fs::create_dir_all(&directory);

    #[cfg(target_os = "windows")]
    let result = std::process::Command::new("explorer")
        .arg(&directory)
        .spawn();

    #[cfg(not(target_os = "windows"))]
    let result = std::process::Command::new("xdg-open")
        .arg(&directory)
        .spawn();

    if result.is_err() {
        notify(window, "Could not open the config folder.");
    }
}

fn dispatch_command(
    window: &AppWindow,
    state: &Rc<RefCell<AppState>>,
    command: &str,
    _autosave_timer: &Rc<Timer>,
) {
    match command {
        "new-note" => create_note(window, state),
        "save" => {
            let _ = save_active(window, state);
        }
        "search" => {
            window.set_sidebar_visible(true);
            window.set_sidebar_tab(1);
        }
        "open-vault" => {
            if let Some(folder) = rfd::FileDialog::new()
                .set_title("Open a Workspace vault")
                .pick_folder()
            {
                open_vault_path(window, state, folder);
            }
        }
        "close-vault" => close_vault(window, state),
        "toggle-sidebar" => window.set_sidebar_visible(!window.get_sidebar_visible()),
        "toggle-inspector" => window.set_right_visible(!window.get_right_visible()),
        "toggle-preview" => window.set_preview_mode(!window.get_preview_mode()),
        "toggle-theme" => {
            let next = (window.global::<Theme>().get_mode() + 1) % 4;
            window.global::<Theme>().set_mode(next);
            state.borrow_mut().settings.theme = models::theme_name(next).to_string();
            persist(state);
        }
        "refresh" => refresh_vault(window, state),
        "delete" => {
            window.set_confirm_title("Move this note to trash?".into());
            window.set_confirm_body(
                "You can restore it later from the Trash view. Nothing is deleted permanently."
                    .into(),
            );
            window.set_confirm_label("Move to trash".into());
            window.set_confirm_action(1);
            window.set_confirm_open(true);
        }
        "settings" => window.set_settings_open(true),
        "projects" => {
            window.set_projects_query("".into());
            window.set_project_creating(false);
            window.set_project_create_error("".into());
            window.set_projects_open(true);
            refresh_projects(window, state);
        }
        "open-config" => open_config_folder(window),
        _ => {}
    }
}

// ---------------------------------------------------------------------------
// Startup
// ---------------------------------------------------------------------------

/// Center the window inside the primary monitor's work area so it never hides
/// behind the taskbar, and shrink it on small screens.
#[cfg(target_os = "windows")]
fn position_window(window: &AppWindow) {
    #[repr(C)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[link(name = "user32")]
    extern "system" {
        fn SystemParametersInfoW(
            action: u32,
            param: u32,
            value: *mut core::ffi::c_void,
            win_ini: u32,
        ) -> i32;
    }

    const SPI_GETWORKAREA: u32 = 0x0030;

    let mut area = Rect {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            &mut area as *mut Rect as *mut core::ffi::c_void,
            0,
        )
    };
    if ok == 0 {
        return;
    }

    let scale = window.window().scale_factor().max(1.0);
    let work_width = (area.right - area.left) as f32 / scale;
    let work_height = (area.bottom - area.top) as f32 / scale;
    if work_width <= 0.0 || work_height <= 0.0 {
        return;
    }

    let width = (work_width - 16.0).clamp(900.0, 1160.0);
    let height = (work_height - 16.0).clamp(520.0, 640.0);
    let x = area.left as f32 / scale + ((work_width - width) / 2.0).max(0.0);
    let y = area.top as f32 / scale + ((work_height - height) / 2.0).max(0.0);

    window.window().set_size(slint::WindowSize::Logical(
        slint::LogicalSize::new(width, height),
    ));
    window.window().set_position(slint::WindowPosition::Logical(
        slint::LogicalPosition::new(x, y),
    ));
}

#[cfg(not(target_os = "windows"))]
fn position_window(_window: &AppWindow) {}

fn main() -> Result<(), slint::PlatformError> {
    let window = AppWindow::new()?;
    window.set_app_version(version::VERSION.into());

    let loaded = settings::load_settings();
    window
        .global::<Theme>()
        .set_mode(models::theme_mode(&loaded.theme));
    apply_ui_settings(&window, &loaded);
    window.set_config_path(
        settings::config_dir()
            .map(|path| path.to_string_lossy().to_string())
            .unwrap_or_default()
            .into(),
    );

    let state = Rc::new(RefCell::new(AppState::new(loaded.clone())));

    // Debounced autosave.
    let autosave_timer = Rc::new(Timer::default());
    {
        let weak = window.as_weak();
        let state = state.clone();
        autosave_timer.start(
            TimerMode::SingleShot,
            Duration::from_millis(800),
            move || {
                if !state.borrow().settings.autosave {
                    return;
                }
                if let Some(window) = weak.upgrade() {
                    if state.borrow().dirty {
                        let _ = save_active(&window, &state);
                    }
                }
            },
        );
    }

    // Debounced preview / outline refresh.
    let preview_timer = Rc::new(Timer::default());
    {
        let weak = window.as_weak();
        let state = state.clone();
        preview_timer.start(
            TimerMode::SingleShot,
            Duration::from_millis(200),
            move || {
                if let Some(window) = weak.upgrade() {
                    refresh_derived(&window, &state);
                }
            },
        );
    }

    refresh_vault_header(&window, &state);
    refresh_models(&window, &state);
    refresh_search_results(&window, &state);
    sync_active(&window, &state);

    // ----- Vault lifecycle -------------------------------------------------
    {
        let weak = window.as_weak();
        let state = state.clone();
        window.on_open_vault(move || {
            let Some(window) = weak.upgrade() else {
                return;
            };
            let mut dialog = rfd::FileDialog::new().set_title("Open a Workspace vault");
            if let Some(last) = state.borrow().vault.clone() {
                dialog = dialog.set_directory(last);
            }
            if let Some(folder) = dialog.pick_folder() {
                open_vault_path(&window, &state, folder);
            }
        });
    }

    {
        let weak = window.as_weak();
        let state = state.clone();
        window.on_open_recent(move |path| {
            let Some(window) = weak.upgrade() else {
                return;
            };
            let folder = PathBuf::from(path.as_str());
            if folder.is_dir() {
                open_vault_path(&window, &state, folder);
            } else {
                {
                    let mut state = state.borrow_mut();
                    state.settings.recent_vaults.retain(|entry| entry != path.as_str());
                    projects::remove_project(&mut state.settings.projects, path.as_str());
                }
                refresh_models(&window, &state);
                persist(&state);
                notify(&window, "That folder is no longer available.");
            }
        });
    }

    {
        let weak = window.as_weak();
        let state = state.clone();
        window.on_close_vault(move || {
            if let Some(window) = weak.upgrade() {
                close_vault(&window, &state);
            }
        });
    }

    // ----- Project switcher ------------------------------------------------
    {
        let weak = window.as_weak();
        let state = state.clone();
        window.on_projects_query_changed(move |query| {
            let Some(window) = weak.upgrade() else {
                return;
            };
            let views = {
                let state = state.borrow();
                build_project_views(&state, query.as_str())
            };
            window.set_projects(model(views));
        });
    }

    {
        let weak = window.as_weak();
        let state = state.clone();
        window.on_project_opened(move |path| {
            let Some(window) = weak.upgrade() else {
                return;
            };
            let folder = PathBuf::from(path.as_str());
            if !folder.is_dir() {
                notify(&window, "That project folder is no longer available.");
                refresh_models(&window, &state);
                return;
            }
            if state.borrow().dirty {
                if !save_active(&window, &state) {
                    return;
                }
            }
            open_vault_path(&window, &state, folder);
        });
    }

    {
        let weak = window.as_weak();
        let state = state.clone();
        window.on_project_open_folder(move || {
            let Some(window) = weak.upgrade() else {
                return;
            };
            let mut dialog = rfd::FileDialog::new().set_title("Open a project folder");
            if let Some(last) = state.borrow().vault.clone() {
                dialog = dialog.set_directory(last);
            }
            if let Some(folder) = dialog.pick_folder() {
                if state.borrow().dirty {
                    if !save_active(&window, &state) {
                        return;
                    }
                }
                open_vault_path(&window, &state, folder);
                window.set_projects_open(false);
            }
        });
    }

    {
        let weak = window.as_weak();
        let state = state.clone();
        window.on_project_new(move || {
            let Some(window) = weak.upgrade() else {
                return;
            };
            let mut dialog = rfd::FileDialog::new().set_title("Choose where to create the project");
            if let Some(last) = state.borrow().vault.clone() {
                dialog = dialog.set_directory(last);
            }
            if let Some(parent) = dialog.pick_folder() {
                window.set_project_create_parent(parent.to_string_lossy().to_string().into());
                window.set_project_create_error("".into());
                window.set_project_creating(true);
            }
        });
    }

    {
        let weak = window.as_weak();
        let state = state.clone();
        window.on_project_created(move |parent, name| {
            let Some(window) = weak.upgrade() else {
                return;
            };
            window.set_project_create_error("".into());
            let dirty = state.borrow().dirty;
            if dirty && !save_active(&window, &state) {
                return;
            }
            match projects::create_project_dir(Path::new(parent.as_str()), name.as_str()) {
                Ok(folder) => {
                    window.set_project_creating(false);
                    window.set_project_create_parent("".into());
                    open_vault_path(&window, &state, folder);
                    window.set_projects_open(false);
                    notify(&window, "Project created.");
                }
                Err(error) => window.set_project_create_error(error.into()),
            }
        });
    }

    {
        let weak = window.as_weak();
        window.on_project_create_cancelled(move || {
            if let Some(window) = weak.upgrade() {
                window.set_project_creating(false);
                window.set_project_create_parent("".into());
                window.set_project_create_error("".into());
            }
        });
    }

    {
        let weak = window.as_weak();
        let state = state.clone();
        window.on_project_renamed(move |path, name| {
            let Some(window) = weak.upgrade() else {
                return;
            };
            let renamed = {
                let mut state = state.borrow_mut();
                projects::rename_project(
                    &mut state.settings.projects,
                    path.as_str(),
                    name.as_str(),
                )
            };
            if renamed {
                refresh_vault_header(&window, &state);
                refresh_models(&window, &state);
                persist(&state);
            } else if name.trim().is_empty() {
                notify(&window, "Enter a project name.");
            } else {
                notify(&window, "That project is no longer in the list.");
            }
        });
    }

    {
        let weak = window.as_weak();
        let state = state.clone();
        window.on_project_removed(move |path| {
            let Some(window) = weak.upgrade() else {
                return;
            };
            let active = {
                let state = state.borrow();
                state
                    .vault
                    .as_ref()
                    .map(|vault| {
                        projects::path_key(&vault.to_string_lossy())
                            == projects::path_key(path.as_str())
                    })
                    .unwrap_or(false)
            };
            if active {
                let dirty = state.borrow().dirty;
                if dirty && !save_active(&window, &state) {
                    return;
                }
                close_vault(&window, &state);
            }
            {
                let mut state = state.borrow_mut();
                projects::remove_project(&mut state.settings.projects, path.as_str());
            }
            refresh_models(&window, &state);
            persist(&state);
            notify(&window, "Project removed from the list. Files stay on disk.");
        });
    }

    {
        let weak = window.as_weak();
        let state = state.clone();
        window.on_refresh(move || {
            if let Some(window) = weak.upgrade() {
                refresh_vault(&window, &state);
            }
        });
    }

    {
        let weak = window.as_weak();
        let state = state.clone();
        window.on_new_note(move || {
            if let Some(window) = weak.upgrade() {
                create_note(&window, &state);
            }
        });
    }

    {
        let weak = window.as_weak();
        let state = state.clone();
        window.on_note_selected(move |path| {
            if let Some(window) = weak.upgrade() {
                select_note(&window, &state, path.as_str());
            }
        });
    }

    {
        let weak = window.as_weak();
        let state = state.clone();
        window.on_save_note(move |content| {
            let Some(window) = weak.upgrade() else {
                return;
            };
            {
                let mut state = state.borrow_mut();
                if let Some(path) = state.active.clone() {
                    if let Some(note) = state.notes.iter_mut().find(|note| note.path == path) {
                        note.content = content.to_string();
                    }
                    state.dirty = true;
                }
            }
            let _ = save_active(&window, &state);
        });
    }

    {
        let weak = window.as_weak();
        let state = state.clone();
        let autosave_timer = autosave_timer.clone();
        window.on_content_changed(move |content| {
            let Some(window) = weak.upgrade() else {
                return;
            };
            let autosave_enabled = {
                let mut state = state.borrow_mut();
                let autosave_enabled = state.settings.autosave;
                if let Some(path) = state.active.clone() {
                    if let Some(note) = state.notes.iter_mut().find(|note| note.path == path) {
                        note.content = content.to_string();
                    }
                    state.dirty = true;
                }
                autosave_enabled
            };

            window.set_save_state(1);
            window.set_status_message("".into());

            if autosave_enabled {
                autosave_timer.restart();
            }
            preview_timer.restart();
        });
    }

    {
        let weak = window.as_weak();
        let state = state.clone();
        window.on_delete_note(move || {
            if let Some(window) = weak.upgrade() {
                window.set_confirm_title("Move this note to trash?".into());
                window.set_confirm_body(
                    "You can restore it later from the Trash view. Nothing is deleted permanently."
                        .into(),
                );
                window.set_confirm_label("Move to trash".into());
                window.set_confirm_action(1);
                window.set_confirm_open(true);
                let _ = &state;
            }
        });
    }

    {
        let weak = window.as_weak();
        let state = state.clone();
        window.on_restore_note(move |path| {
            if let Some(window) = weak.upgrade() {
                restore_trashed(&window, &state, path.as_str());
            }
        });
    }

    {
        let weak = window.as_weak();
        let state = state.clone();
        window.on_empty_trash(move || {
            if let Some(window) = weak.upgrade() {
                empty_trash(&window, &state);
            }
        });
    }

    // ----- Filters / search ------------------------------------------------
    {
        let weak = window.as_weak();
        let state = state.clone();
        window.on_search(move |query| {
            let Some(window) = weak.upgrade() else {
                return;
            };
            state.borrow_mut().filter = query.to_string();
            refresh_models(&window, &state);
            refresh_search_results(&window, &state);
        });
    }

    {
        let weak = window.as_weak();
        let state = state.clone();
        window.on_tag_selected(move |name| {
            let Some(window) = weak.upgrade() else {
                return;
            };
            state.borrow_mut().active_tag = name.to_string();
            window.set_active_tag(name.clone());
            refresh_models(&window, &state);
            refresh_search_results(&window, &state);
        });
    }

    {
        let weak = window.as_weak();
        let state = state.clone();
        window.on_wiki_link(move |target| {
            if let Some(window) = weak.upgrade() {
                open_wiki_link(&window, &state, target.as_str());
            }
        });
    }

    // ----- Settings --------------------------------------------------------
    {
        let state = state.clone();
        window.on_theme_changed(move |mode| {
            state.borrow_mut().settings.theme = models::theme_name(mode).to_string();
            persist(&state);
        });
    }

    {
        let state = state.clone();
        let autosave_timer = autosave_timer.clone();
        window.on_set_autosave(move |enabled| {
            {
                let mut state = state.borrow_mut();
                state.settings.autosave = enabled;
            }
            if enabled && state.borrow().dirty {
                autosave_timer.restart();
            } else if !enabled {
                autosave_timer.stop();
            }
            persist(&state);
        });
    }

    {
        let weak = window.as_weak();
        let state = state.clone();
        window.on_set_font_size(move |size| {
            let Some(window) = weak.upgrade() else {
                return;
            };
            let clamped = size.clamp(11.0, 20.0);
            window.set_editor_font_size(clamped);
            state.borrow_mut().settings.editor_font_size = clamped;
            persist(&state);
        });
    }

    {
        let weak = window.as_weak();
        window.on_open_config(move || {
            if let Some(window) = weak.upgrade() {
                open_config_folder(&window);
            }
        });
    }

    // ----- Command palette -------------------------------------------------
    {
        let weak = window.as_weak();
        let state = state.clone();
        window.on_palette_opened(move || {
            let Some(window) = weak.upgrade() else {
                return;
            };
            state.borrow_mut().palette_query.clear();
            let items = {
                let state = state.borrow();
                build_palette(&state, "")
            };
            window.set_palette_items(model(items));
            window.set_palette_selected(0);
        });
    }

    {
        let weak = window.as_weak();
        let state = state.clone();
        window.on_palette_query_changed(move |query| {
            let Some(window) = weak.upgrade() else {
                return;
            };
            state.borrow_mut().palette_query = query.to_string();
            let items = {
                let state = state.borrow();
                build_palette(&state, query.as_str())
            };
            window.set_palette_items(model(items));
            window.set_palette_selected(0);
        });
    }

    {
        let weak = window.as_weak();
        let state = state.clone();
        let autosave_timer = autosave_timer.clone();
        window.on_palette_accepted(move |path, kind| {
            let Some(window) = weak.upgrade() else {
                return;
            };
            match kind {
                0 => dispatch_command(&window, &state, path.as_str(), &autosave_timer),
                1 => select_note(&window, &state, path.as_str()),
                2 => {
                    state.borrow_mut().active_tag = path.to_string();
                    window.set_active_tag(path.clone());
                    refresh_models(&window, &state);
                    refresh_search_results(&window, &state);
                }
                _ => {}
            }
        });
    }

    // ----- Confirmations ---------------------------------------------------
    {
        let weak = window.as_weak();
        let state = state.clone();
        window.on_confirm_accept(move || {
            let Some(window) = weak.upgrade() else {
                return;
            };
            let action = window.get_confirm_action();
            window.set_confirm_action(0);
            match action {
                1 => delete_active(&window, &state),
                2 => empty_trash(&window, &state),
                _ => {}
            }
        });
    }

    window.on_confirm_cancel(move || {});

    // ----- Window chrome ---------------------------------------------------
    {
        let weak = window.as_weak();
        window.on_window_minimize(move || {
            if let Some(window) = weak.upgrade() {
                window.window().set_minimized(true);
            }
        });
    }

    {
        let weak = window.as_weak();
        window.on_window_maximize(move || {
            if let Some(window) = weak.upgrade() {
                let target = window.window();
                target.set_maximized(!target.is_maximized());
            }
        });
    }

    {
        let weak = window.as_weak();
        let state = state.clone();
        window.on_window_close(move || {
            let Some(window) = weak.upgrade() else {
                return;
            };
            if state.borrow().dirty {
                let _ = save_active(&window, &state);
            }
            persist_ui_state(&window, &state);
            let _ = window.hide();
            let _ = slint::quit_event_loop();
        });
    }

    {
        let weak = window.as_weak();
        let state = state.clone();
        window.window().on_close_requested(move || {
            if let Some(window) = weak.upgrade() {
                if state.borrow().dirty {
                    let _ = save_active(&window, &state);
                }
                persist_ui_state(&window, &state);
            }
            slint::CloseRequestResponse::HideWindow
        });
    }

    // ----- Restore the previous session -----------------------------------
    let last_vault = loaded
        .last_vault
        .as_ref()
        .map(PathBuf::from)
        .filter(|path| path.is_dir());

    if let Some(folder) = last_vault {
        open_vault_path(&window, &state, folder);
    } else if loaded.last_vault.is_some() {
        {
            let mut state = state.borrow_mut();
            state.settings.last_vault = None;
        }
        persist(&state);
        refresh_models(&window, &state);
    }

    window.show()?;
    position_window(&window);
    slint::run_event_loop()
}

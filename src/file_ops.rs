use crate::models::Note;
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

const IGNORED_DIRS: &[&str] = &[
    ".workspace",
    ".obsidian",
    ".git",
    "node_modules",
    "target",
    "dist",
];

const MAX_FILE_SIZE: u64 = 2 * 1024 * 1024; // 2 MB

/// Walk the vault and return a list of notes.
pub fn walk_vault(vault_path: &Path) -> Vec<Note> {
    let mut notes = Vec::new();

    for entry in WalkDir::new(vault_path)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| {
            // Filter out ignored directories
            !e.file_name()
                .to_str()
                .map(|s| IGNORED_DIRS.contains(&s))
                .unwrap_or(false)
        })
    {
        let entry = match entry {
            Ok(e) => e,
            Err(_) => continue,
        };

        if !entry.file_type().is_file() {
            continue;
        }

        let path = entry.path();
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_lowercase();

        if ext != "md" && ext != "txt" {
            continue;
        }

        // Check file size
        if let Ok(meta) = entry.metadata() {
            if meta.len() > MAX_FILE_SIZE {
                continue;
            }
        }

        if let Some(note) = read_note(vault_path, path) {
            notes.push(note);
        }
    }

    notes
}

/// Read a single note into a Note struct.
pub fn read_note(vault_path: &Path, path: &Path) -> Option<Note> {
    let content = fs::read_to_string(path).ok()?;
    let rel_path = path
        .strip_prefix(vault_path)
        .ok()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_else(|| path.to_string_lossy().replace('\\', "/"));

    let name = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Untitled")
        .to_string();

    let modified = fs::metadata(path)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64);

    let created = None; // Creation time is not portable; can be filled from metadata on Windows later.

    Some(Note {
        path: path.to_string_lossy().to_string(),
        rel_path,
        name,
        content,
        modified,
        created,
    })
}

/// Save a note to disk.
pub fn save_note(path: &Path, content: &str) -> Result<(), String> {
    // Create parent directories if they don't exist
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(path, content).map_err(|e| e.to_string())
}

/// Copy an existing note into the vault's backup folder before overwriting.
pub fn backup_file(vault: &Path, path: &Path) -> Option<PathBuf> {
    if !path.is_file() {
        return None;
    }
    let backup_dir = vault.join(".workspace").join("backups");
    fs::create_dir_all(&backup_dir).ok()?;
    let file_name = path.file_name()?.to_string_lossy().to_string();
    let timestamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let dest = backup_dir.join(format!("{}-{}", timestamp, file_name));
    fs::copy(path, &dest).ok()?;
    Some(dest)
}

/// List notes currently held in the vault trash.
pub fn list_trash(vault: &Path) -> Vec<Note> {
    let trash_dir = vault.join(".workspace").join("trash");
    let mut notes = Vec::new();
    if !trash_dir.is_dir() {
        return notes;
    }
    if let Ok(entries) = fs::read_dir(&trash_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() {
                if let Some(mut note) = read_note(vault, &path) {
                    note.name = path
                        .file_name()
                        .map(|f| f.to_string_lossy().to_string())
                        .unwrap_or_else(|| "trashed".to_string());
                    notes.push(note);
                }
            }
        }
    }
    notes
}

/// Restore a trashed file back into the vault root.
pub fn restore_trash(vault: &Path, trashed_path: &Path) -> Result<PathBuf, String> {
    let file_name = trashed_path
        .file_name()
        .map(|f| f.to_string_lossy().to_string())
        .ok_or_else(|| "bad trash file name".to_string())?;

    // Stored name format: YYYYMMDD-HHMMSS-originalname
    let original = file_name
        .splitn(3, '-')
        .nth(2)
        .unwrap_or(&file_name)
        .to_string();

    let dest = vault.join(&original);
    if dest.exists() {
        // Avoid clobbering: add a numeric suffix
        let stem = Path::new(&original)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("note");
        let ext = Path::new(&original)
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("md");
        let mut i = 1;
        let mut candidate = vault.join(format!("{} (restored).{}", stem, ext));
        while candidate.exists() {
            candidate = vault.join(format!("{} (restored {}).{}", stem, i, ext));
            i += 1;
        }
        fs::rename(trashed_path, &candidate).map_err(|e| e.to_string())?;
        return Ok(candidate);
    }

    fs::rename(trashed_path, &dest).map_err(|e| e.to_string())?;
    Ok(dest)
}

/// Permanently remove every file currently held in the vault trash.
pub fn empty_trash(vault: &Path) -> Result<usize, String> {
    let trash_dir = vault.join(".workspace").join("trash");
    if !trash_dir.is_dir() {
        return Ok(0);
    }
    let mut removed = 0;
    for entry in fs::read_dir(&trash_dir).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        if path.is_file() {
            fs::remove_file(&path).map_err(|e| e.to_string())?;
            removed += 1;
        }
    }
    Ok(removed)
}

/// Resolve a path within the vault safely.
pub fn safe_path(vault_path: &Path, rel: &str) -> Option<PathBuf> {
    let candidate = vault_path.join(rel);
    let canonical_vault = vault_path.canonicalize().ok()?;
    let canonical_candidate = candidate.canonicalize().ok()?;

    if canonical_candidate.starts_with(&canonical_vault) {
        Some(canonical_candidate)
    } else {
        None
    }
}

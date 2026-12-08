# Changelog

All notable changes to Workspace are recorded here. The project follows
[Semantic Versioning](https://semver.org/).

Workspace was rebuilt natively in Rust + Slint and restarted at **0.0.1**. The
earlier 1.0.0 and 1.1.0 native releases are archived in
[`CHANGELOG-1.x.md`](CHANGELOG-1.x.md); history for the retired Tauri/React
implementation (0.1.0 – 0.4.0) remains in
[`legacy/CHANGELOG.md`](legacy/CHANGELOG.md).

## [0.0.1] — 2026-12-08

Fresh baseline for the native application, adding a project switcher for local
folders. Notes remain ordinary `.md` / `.txt` files; nothing is renamed or moved
on disk.

### Added

- **Project switcher** — a centred overlay listing known local projects with
  display name, folder path, last-opened time, and the last note opened in each
  project. The active project is marked, and folders that no longer exist are
  shown as unavailable.
- **Open, create, rename, remove** — open a known project, pick another folder,
  or create a new empty project folder. Rename changes the display label only;
  remove takes the project off the list and leaves its files untouched.
- **Per-project resume** — each project remembers its own last note. Switching
  projects saves any pending edit first, then reopens that note.
- **Auto-resume on launch** — the last vault and note restore as before, now
  driven by the project list.
- **Project entry points** — the titlebar vault chip, rail folder button,
  sidebar folder button, onboarding “Open a project”, and the **Switch project**
  command in the palette all open the switcher. `Ctrl O` still opens the native
  folder picker directly.
- **Settings migration** — older `recent_vaults` entries seed the project list
  once, so existing installs start with their recent folders. The project list
  is capped at 24 entries, most recently opened first.

### Changed

- Version restarted at **0.0.1** as a fresh baseline. The previous 1.0.0 and
  1.1.0 native changelog entries are archived in `CHANGELOG-1.x.md`.

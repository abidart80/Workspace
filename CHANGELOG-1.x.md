# Archived native changelog — 1.0.0 and 1.1.0

This file preserves the native Workspace releases before the project was
restarted at **0.0.1**. Current history lives in [`CHANGELOG.md`](CHANGELOG.md).
History for the retired Tauri/React implementation (0.1.0 – 0.4.0) is in
[`legacy/CHANGELOG.md`](legacy/CHANGELOG.md).

## [1.1.0] — 2026-12-08

Two additional dark palettes, rebuilt natively from the **Minimal Dark Slate
Theme** for Obsidian and its Odysseus companion snippet. Both are original
designs by Abidart80; no CSS, plugin code, or Obsidian assets are used.

### Added

- **Minimal Dark Slate** — One Dark slate surfaces (`#282c34`), coral accent
  (`#e06c75`), pale-cyan links and tags (`#9cdef2`), coloured preview headings,
  a monospace interface, and tighter 4/6/8 px corners.
- **Odysseus Slate** — near-black surfaces (`#0b0e14`), coral accent
  (`#f4728e`), cyan links (`#7dd3fc`), indigo selection, and a monospace
  interface.
- Theme cycling now covers all four modes from the titlebar button, the rail
  button, the command palette, and Settings.
- A four-card Appearance picker in Settings, each with a live palette swatch.
- Shared link, heading, and tag tokens so the preview and tag list follow the
  active palette.

### Changed

- `settings.json` accepts `"slate"` and `"odysseus"`; missing or unknown values
  still fall back to `"dark"`, so existing settings keep working.
- The native changelog baseline is now labelled **1.0.0**, matching the version
  documented in the README and the application metadata.

## [1.0.0] — 2026-12-07

First native release. Workspace is now a single self-contained Windows
executable built with Rust and Slint — no HTML, CSS, JavaScript, TypeScript,
Electron, Tauri, or WebView2.

### Added

- **Native desktop shell** — borderless window with a custom title bar, drag
  area, search entry, theme switch, panel toggles, and Windows
  minimise / maximise / close buttons. Opens centred in the desktop work area
  and resizes down to 980 × 600.
- **Three-column studio** — icon rail, contextual sidebar, editor/preview, and
  an inspector, with draggable splitters and persisted pane sizes.
- **Dark and light themes** — the original warm-coral / charcoal palette, ported
  exactly to native tokens. No system-follow mode by design.
- **Embedded type** — Inter and Fira Code variable fonts ship inside the
  executable, so nothing needs installing.
- **Native Markdown editor** — reusable `TextInput` with word wrap, themed
  selection, scroll-to-caret, 11–20 px font size, and autosave 800 ms after
  typing stops.
- **Native preview** — block rendering through `StyledText` for headings,
  paragraphs, lists, quotes, fenced code, rules, task checkboxes, and inline
  bold, italic, code, and links.
- **Vault workflow** — open/close any folder of `.md` / `.txt` files, recent
  vaults, onboarding screen, and full session restore (vault, note, theme,
  panel sizes, sidebar tab, autosave, font size).
- **Search** — the AST query engine with implicit AND, quoted phrases, `OR`,
  negation, `file:` / `title:` / `path:` / `tag:` / `content:`, `task:`,
  `[key:value]` properties, `line:(...)`, `section:(...)`, and `/regex/`.
- **Knowledge tools** — outline, headings, inline and frontmatter tags, wiki
  links `[[Note]]` / `[[Note#Heading]]` / `[[Note#^block]]`, embeds, and
  backlinks.
- **Recovery** — deletes move to `.workspace/trash` (restore or empty), and
  saves keep timestamped copies under `.workspace/backups`.
- **Command palette and settings** — `Ctrl P` for commands, notes, and tags;
  an overlay for theme, autosave, font size, vault shortcuts, config folder, and
  the keyboard reference.
- **Product identity** — Windows file metadata (product name, description,
  version, copyright), a multi-size brand icon generated from
  `brand/My-Logo.svg`, and the version shown in the palette and settings
  footers.

### Changed

- The web frontend (React + Vite) and the Tauri backend are replaced by a Rust
  core and a Slint UI. The original code is retained under `legacy/` for
  reference only and is not built or shipped.
- The release profile targets low-end PCs: `opt-level = "z"`, LTO, one codegen
  unit, stripped symbols, `panic = "abort"`, and embedded fonts.

### Removed

- Out of scope for 1.0.0: graph view, version-history UI, export
  (DOCX / PDF / HTML), templates and daily notes, Vim mode, folding,
  math/Mermaid, callouts, and the property editor.

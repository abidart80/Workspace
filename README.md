# Workspace

A local-first Markdown knowledge studio for Windows — rebuilt as a **100% native
desktop application** in **Rust + Slint**. No HTML, CSS, JavaScript, TypeScript,
Electron, Tauri, or WebView2. Your notes are ordinary `.md` files in a folder you
choose: no account, no cloud, no lock-in.

The original Tauri/React implementation is preserved under `legacy/` for
reference. This document describes the native rewrite.


## Licence & Attribution

Workspace's source code is licensed under the [MIT License](LICENSE).

Workspace is an original application. Its Doc view, Properties panel, and
export pipeline were designed after studying the behaviour of other local-first
writing tools, including Odysseus AI and Obsidian. No source code, icons, fonts,
screenshots, or brand assets from those projects are included in this
repository. See [ATTRIBUTION.md](ATTRIBUTION.md) for the full provenance and
third-party licence list.


---

## Status

The native application is a working baseline for the planned scope. It targets
low-end PCs: one small native executable, no web runtime, minimal idle work, and
a software/GPU renderer chosen automatically by Slint.

Current release: **0.0.1**, a fresh baseline. See `CHANGELOG.md` for current
history, `CHANGELOG-1.x.md` for the archived 1.0.0 / 1.1.0 native releases, and
`legacy/CHANGELOG.md` for the retired Tauri/React app.

### Interface

- **Borderless native shell** — custom title bar with drag area, search entry,
  theme switch, panel toggles, and Windows minimise / maximise / close
  buttons. The window is centred inside the desktop work area and is resizable
  down to 980 × 600.
- **Three-column studio** — icon rail, contextual sidebar, editor/preview, and
  an inspector; the sidebar and inspector can be toggled, both with draggable
  splitters.
- **Four themes** — Workspace Dark and Light keep the original warm-coral
  palette; **Minimal Dark Slate** brings the One Dark slate look with cyan
  links and coloured headings; **Odysseus Slate** is a near-black variant with
  coral accents and indigo selection. Both slate palettes use a monospace
  interface and are selectable in Settings or by cycling the theme button.
- **Embedded type** — Inter for reading and UI, Fira Code for the editor and
  for the slate interfaces. Both variable fonts ship inside the executable, so
  no font installation is needed.
- **Onboarding** — a focused welcome screen with recent vaults for first-run and
  closed-vault states.
- **Project switcher** — a centred overlay listing known local projects with
  their folder path, last-opened time, and last note. Open, create, rename, or
  remove projects without moving anything on disk. The switcher opens from the
  titlebar vault chip, the rail and sidebar folder buttons, onboarding, or the
  **Switch project** palette command.
- **Session restore** — reopening the app restores the last vault, note, theme,
  panel sizes, sidebar tab, autosave setting, and editor font size. Each project
  also remembers its own last note.

### Notes and editing

- **Open a project (vault)** — pick any folder; reads `.md` and `.txt` files,
  skipping hidden folders (`node_modules`, `.git`, `.workspace`, etc.). Open
  folders join the project switcher automatically.
- **Projects** — create a new empty project folder, open an existing one, rename
  its display label, or remove it from the switcher. Renaming and removing never
  touch the folder or its files.
- **Notes** — create, open, rename via creation, edit, and save.
- **Plain-text editor** — native `TextInput` with word wrap, themed selection,
  scroll-to-caret, adjustable font size (11–20 px), and autosave 800 ms after
  typing stops.
- **Live preview** — native block rendering of headings, paragraphs, lists,
  quotes, fenced code, horizontal rules, task checkboxes, and inline bold,
  italic, code, and links. Rendering uses `StyledText`, not a web page.
- **Markdown reading** — frontmatter, `#tags`, wiki links `[[Note]]`,
  `[[Note#Heading]]`, `[[Note#^block]]`, and embeds `![[...]]`.
- **Trash** — deleting moves the note into `.workspace/trash` with a timestamp;
  the Trash view can restore a note or empty the trash permanently.
- **Search** — AST-based query engine with implicit AND, quoted phrases,
  uppercase `OR`, `-negation`, `file:` / `title:` / `path:` / `tag:` /
  `content:`, `task:`, `task-todo:` / `task-done:`, `[key:value]` properties,
  `line:(a b)`, `section:(a b)`, and `/regex/` literals.
- **Inspector** — outline of headings (click to scroll), backlinks, note info,
  and frontmatter properties.
- **Tags and backlinks** — inline and frontmatter tags, plus notes that link to
  the active note.
- **Command palette** — `Ctrl P`: commands, notes, and tags in one searchable
  list with arrow-key navigation; selecting a note or tag navigates instantly.
- **Settings overlay** — theme picker, autosave, editor font size, vault
  shortcuts, config folder, and a keyboard reference. Settings are written
  automatically.

### Keyboard shortcuts

| Action | Shortcut |
| --- | --- |
| Command palette | `Ctrl P` |
| Save note | `Ctrl S` |
| New note | `Ctrl N` |
| Open folder | `Ctrl O` |
| Toggle sidebar | `Ctrl B` |
| Search across the vault | `Ctrl Shift F` |
| Toggle preview | `Ctrl E` |
| Close overlay / cancel | `Esc` |

### Out of scope for this baseline

Graph view, version history, export (DOCX/PDF/HTML), templates and daily notes,
Vim mode, folding, math/Mermaid, callouts, and a property editor. These remain
candidates for a later release.

---

## Install and run

### Build the native executable

Double-click **`rebuild.bat`** (or run it from a terminal). It:

1. closes a running `workspace.exe` so the linker can replace it,
2. runs the test suite,
3. builds the optimised release binary,
4. copies it to `dist\Workspace.exe`.

Or build directly with Cargo:

```
cargo build --release
```

The build output is written to:

```
target\release\workspace.exe
```

`dist\Workspace.exe` is a standalone copy you can run or share. Release builds
hide the console window and open the app directly.

### Run in developer mode

```
cargo run
```

### Run the tests

```
cargo test
```

The test suite covers frontmatter and block parsing, heading/tag/wiki-link
recognition, the search evaluator, project list migration and ordering, settings
compatibility (including UTF-8 BOM tolerance), and version/changelog consistency.

### Versioning

`Cargo.toml` is the only place the version is set. To release a new version:

1. Change `version = "0.0.1"` in `Cargo.toml`
   (patch `0.0.2`, feature `0.1.0`, or breaking `1.0.0`).
2. Add a matching `## [0.0.2] — date` section at the top of `CHANGELOG.md`.
   The test suite fails if this is missing.
3. Run `rebuild.bat`.

The new number is then used everywhere automatically: Windows file properties
(Product name / File version), the command-palette footer, the Settings footer,
and the `dist\Workspace.exe` build.

### Working with an AI agent

`WORKSPACE_AI_UPDATE_PROMPT.md` is the operating contract for AI-assisted
changes: gated parts (plan → core → UI → verify), the design and native-only
freezes, build/version steps, and a status-tagged feature backlog. The retired
Tauri/React roadmap is archived at `legacy\AI_UPDATE_PROMPT-v0.md`.

---

## Where your data lives

- **Notes:** wherever your vault folder is. Plain `.md` / `.txt` files.
- **Trash:** deleted notes move to `<vault>\.workspace\trash\`.
- **Backups:** automatic saves keep a timestamped copy in
  `<vault>\.workspace\backups\`.
- **Preferences:** theme and settings live in
  `%APPDATA%\Workspace\settings.json`. Nothing leaves your PC.

Workspace makes no network requests.

---

## Project layout

```
Workspace
├─ src\                    Rust core
│  ├─ main.rs              app entry, Slint wiring, callbacks, window
│  ├─ models.rs            shared data structures and defaults
│  ├─ file_ops.rs          vault walk, saves, backups, trash
│  ├─ markdown.rs          frontmatter, links, tags, headings, blocks
│  ├─ search.rs            query tokenizer + AST parser
│  ├─ search_eval.rs       AST evaluation + result building
│  ├─ settings.rs          persisted app settings
│  ├─ projects.rs          project list, migration, notes, folder creation
│  └─ version.rs           version constant + changelog consistency test
├─ ui\                     native Slint UI
│  ├─ main.slint           shell composition and focus/shortcut handling
│  ├─ theme.slint          palette tokens, fonts, metrics
│  ├─ titlebar.slint       custom window chrome
│  ├─ sidebar.slint        rail + notes/search/tags/backlinks/trash
│  ├─ editor.slint         toolbar, editor, note header
│  ├─ preview.slint        native block preview renderer
│  ├─ rightpanel.slint     outline, links, info
│  ├─ overlays.slint       command palette, settings, confirmations
│  ├─ project_switcher.slint  project list, create, rename, remove
│  ├─ onboarding.slint     empty-vault welcome screen
│  ├─ statusbar.slint      vault path, counts, save state
│  ├─ widgets.slint        shared buttons, chips, tabs, fields
│  ├─ icons.slint          vector icon set
│  ├─ types.slint          structures shared with Rust
│  └─ fonts\               embedded Inter and Fira Code (OFL)
├─ brand\                  logo source + generated workspace.ico
├─ tools\icon-gen\         one-off SVG → ICO generator (not part of the app)
├─ dist\                   ready-to-run release copy (git-ignored)
├─ build.rs                Slint hook + generated Windows version resource
├─ Cargo.toml              Rust/native build configuration
├─ rebuild.bat             one-click test + release build
├─ CHANGELOG.md            current release history
├─ CHANGELOG-1.x.md        archived 1.0.0 / 1.1.0 native history
├─ WORKSPACE_AI_UPDATE_PROMPT.md  AI operating contract + feature backlog
└─ legacy\                 retired Tauri/React app + archived roadmap
```

---

## Under the hood

- **Rust** core with no runtime web layer.
- **Slint 1.19** declarative native UI; fonts are embedded and the release
  profile is tuned for size (`opt-level = "z"`, LTO, one codegen unit, stripped,
  `panic = "abort"`).
- **serde / serde_yaml / serde_json** for settings and frontmatter.
- **walkdir** for vault traversal, **regex** for link/tag/query parsing.
- **chrono** for timestamps and trash/backup names.
- **rfd** for the native folder picker.
- **Windows integration** — borderless window via Slint, custom chrome, and
  work-area-aware initial placement.

---

## Licence

Workspace is released under the **MIT License**. See `LICENSE` for the full
text and `ATTRIBUTION.md` for design provenance and third-party licences.

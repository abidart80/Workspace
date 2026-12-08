# WordCraft study note (REA)

**Purpose.** Record what was inspected in the public WordCraft archive
(`wordcraft-main.zip`, v0.18.1) before implementing Workspace's Doc view,
Properties panel, and export pipeline. This is a provenance document, not a
copy of the project.

**Method.** The archive was read in place at `C:\New\Updates\wordcraft-main.zip`
without extracting or modifying it. Evidence below cites archive paths and the
specific behaviour observed. Workspace's implementation is original and lives
entirely in `C:\New\Workspace`.

---

## 1. Licence position

| File | Evidence |
| --- | --- |
| `wordcraft-main/LICENSE-MIT` | MIT License, “Copyright (c) 2026 ArtCraft Team and the WordCraft contributors”. |
| `wordcraft-main/LICENSE-APACHE` | Apache License 2.0. |
| `wordcraft-main/crates/*/Cargo.toml` | Crates declare the workspace dual licence. |

WordCraft is therefore dual-licensed **MIT / Apache-2.0**. Studying it is
permitted, and a fork would be permitted with attribution. Workspace instead
uses a clean-room approach:

- No WordCraft source file was copied or adapted.
- No ArtCraft/WordCraft icons, fonts, screenshots, UI strings, or other brand
  assets are used.
- Workspace's own visual system (coral/charcoal, Fira Code UI, Inter reading
  surface, rail/sidebar/editor geometry) is unchanged.
- The new code is MIT-licensed Workspace code; see `LICENSE` and
  `ATTRIBUTION.md`.

---

## 2. Document model

Evidence paths:

- `crates/doc/src/document.rs` — document/section model and page setup.
- `crates/doc/src/para.rs`, `crates/doc/src/para/run.rs` — paragraphs and runs.
- `crates/doc/src/props/char_props.rs`, `para_props.rs`, `table_props.rs` —
  character, paragraph, and table property types.
- `crates/doc/src/block.rs`, `numbering.rs`, `fields.rs` — block structure,
  numbered lists, and fields.

Observed design: a document is a tree of sections → blocks → paragraphs/runs,
with explicit character and paragraph properties, rather than a flat string.
That is the right model for a word processor, but it is heavier than Workspace
needs because Markdown remains Workspace's source of truth.

**Workspace decision.** `src/lib/docmodel.ts` converts a Markdown note into a
flat list of editable blocks (paragraph, h1–h6, bullet, ordered, quote, code,
table, image, divider) and serialises it back to Markdown. Inline marks are
HTML-in-contentEditable on screen and Markdown on disk. Frontmatter is carried
through untouched.

---

## 3. Canvas, zoom, and caret behaviour

Evidence paths:

- `crates/ui-egui/src/canvas.rs` — page view, zoom state, scroll and layout.
- `crates/ui-egui/src/canvas/caret.rs` — caret paint, blink and glide.
- `crates/ui-egui/src/canvas/geometry.rs` — zoom/geometry helpers.
- `crates/ui-egui/src/canvas/pages.rs` — page painting and spacing.
- `docs/ui-parity.md` — measured behaviour catalogue.

Specific evidence read from those files:

- Zoom is clamped with `app.session.view.zoom.clamp(0.1, 5.0)` and rounded to
  whole percent when written back to the session.
- The reading view uses a narrower clamp: `read_zoom.clamp(0.75, 1.5)`.
- Caret blink: `let on = ((since_ms / 530.0) as u64).is_multiple_of(2);`
  with repaint scheduled at `530 - (since_ms % 530)`.
- `docs/ui-parity.md` records: caret motion glides over **100 ms** with
  `cubic-bezier(0, 0, 0, 1)`; blink is **530 ms on/off with 100 ms fades**;
  clicks and scripted moves do not glide.
- The same document records that animation follows the OS reduced-motion
  setting and can be disabled; Workspace already honours
  `prefers-reduced-motion` globally.

**Workspace decision.** Doc zoom is clamped to **50 %–200 %** in 10 % steps,
which suits a Markdown page and keeps text usable. Page motion uses the
existing `--ease` token and the global reduced-motion rule. Caret timing is
left to the platform text caret rather than reimplemented, avoiding a divergent
custom caret. These are deliberate behaviour-similarity choices, not code
reuse.

---

## 4. Export formats

Evidence paths:

- `crates/formats/src/lib.rs` — plain text, Markdown, HTML/MHT, RTF,
  OpenDocument Text (`odt`, `ott`, `fodt`), and LaTeX (`tex`, `latex`, `ltx`);
  import and export entry points.
- `crates/docx/src/lib.rs` — Microsoft Word package reader/writer.
- `crates/pdf/src/export.rs`, `crates/pdf/src/exporter/*` — PDF export.
- `crates/ui-egui/src/app/commands.rs` — export commands in the UI.
- `crates/engine/tests/strict_export.rs` — export conformance checks.

**Workspace decision.** Implement the formats users actually exchange:
**PDF, DOCX, ODT, HTML, RTF, TXT, Markdown, LaTeX**. The Rust module
`src-tauri/src/export.rs` writes all non-PDF formats locally, including a small
in-repo stored-entry ZIP writer for DOCX/ODT. PDF uses the desktop webview's
system print dialog, so no PDF engine or network dependency is added. Markdown
export is byte-for-byte the note; the other formats are generated from the
Markdown block model.

---

## 5. Properties

Evidence paths:

- `crates/doc/src/props/*` — typed property storage.
- `crates/ui-egui/src/app/*` — property editing surfaces.
- `docs/ui-parity.md` — property/panel behaviour notes.

Observed pattern: small typed key/value rows with add/remove affordances and
inline editing. Workspace mirrors that interaction pattern with an original
design:

- `src/lib/frontmatter.ts` parses and writes a practical YAML subset, preserving
  unknown keys in file order.
- `src/components/PropertiesPanel.tsx` renders two variants: a compact editor
  header strip (title, date/time, tags, tasks, topic) and a full right-panel
  tab with typed add/remove.
- Both surfaces share one Zustand store and the note's frontmatter, so edits in
  one appear immediately in the other and autosave normally.

---

## 6. What was not taken

- No Rust or TypeScript source from WordCraft.
- No `.ico`, `.svg`, icon font, theme file, or screenshot.
- No WordCraft/ArtCraft names, logos, or marketing copy.
- No WordCraft-specific document format; Workspace stays Markdown-first.

The result is intentionally **behaviour-compatible where it matters** (page
layout, style controls, zoom limits, export coverage, properties editing) and
**visually Workspace** everywhere.

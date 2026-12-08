# Attribution and provenance

Workspace is an original, local-first Markdown studio. This file records what
was studied while building it and the licences of the third-party components we
ship.

## Design

The visual language — warm coral on charcoal, the rail/sidebar/editor layout,
Inter on the reading surface, Fira Code in the editor — comes from the original
Workspace theme. The native rewrite ports those design tokens and interaction
patterns rather than copying any web assets.

An earlier exploration also studied **Odysseus AI** (a Rust word processor
published under a dual **MIT / Apache-2.0** licence) and **Obsidian** to
understand interaction behaviour such as document paging and caret timing. No
source code, branding, icons, typefaces, screenshots, or other assets from
either project were copied into Workspace. Workspace's implementation and design
system are original.

## Themes

**Minimal Dark Slate Theme** and its **Odysseus Slate** companion snippet were
created by **Abidart80** for Obsidian. Their palettes — One Dark slate with
coral and cyan, and the near-black Odysseus surfaces — were re-implemented as
native Slint tokens in `ui/theme.slint`. No CSS, Obsidian plugin code, web
assets, or third-party theme files are shipped with Workspace.

## Third-party software

| Component                     | Licence                                       | Use                                     |
| ----------------------------- | --------------------------------------------- | --------------------------------------- |
| Slint 1.19                    | GPL-3.0 / Slint Royalty-free 2.0 / commercial | Native UI toolkit                       |
| Serde, serde_json, serde_yaml | MIT / Apache-2.0                              | Serialization and frontmatter           |
| Walkdir                       | MIT / Unlicense                               | Vault traversal                         |
| Regex                         | MIT / Apache-2.0                              | Link, tag, and query parsing            |
| Chrono                        | MIT / Apache-2.0                              | Timestamps and backup names             |
| rfd                           | MIT                                           | Native folder picker                    |
| Inter (variable)              | SIL Open Font License 1.1                     | Reading and interface typeface          |
| Fira Code (variable)          | SIL Open Font License 1.1                     | Editor and code typeface                |
| Lucide                        | ISC                                           | Interface icon geometry and inspiration |

Build-time tools (not included in the shipped executable): **embed-resource**
(MIT) embeds the Windows version resource, and **resvg** (MPL-2.0) with **png**
(MIT / Apache-2.0) powers the one-off `tools/icon-gen` icon generator.

The fonts are embedded in the executable; they are not installed system-wide.
Slint is used as a library and is distributed under its own terms — review the
Slint licence that applies to your distribution before publishing a build.

The `legacy/` folder preserves the original Tauri/React/TypeScript
implementation for reference only. Its dependencies (Tauri, React, CodeMirror,
and so on) are **not** part of the native executable and are not shipped.

## Your content

Notes remain ordinary Markdown files in your vault. Workspace makes no network
requests; saves, backups, and trash operations stay on your machine.

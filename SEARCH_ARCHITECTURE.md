# Advanced search architecture

This document records the design chosen for Workspace's global search and why.

## Context (inferred from the project)

- **Stack:** Tauri 2 (Rust) shell + React/TypeScript frontend, Zustand state.
- **Data:** local-first Markdown files with optional YAML frontmatter. Notes are
  plain `.md`/`.txt` files in a user-chosen vault folder.
- **Scale target:** about 5,000 short-to-medium notes per vault, searched as the
  user types.
- **Constraints:** no account, no database, no runtime network calls, all file
  reads through the vault path-safety checks.

## Recommendation: client-side corpus + AST evaluation

Use a **hybrid local design**:

1. Rust exposes `search_corpus`: one command that walks the vault with the
   existing `iter_notes` filter, skips hidden/ignored folders and files larger
   than 2 MB, and returns `{ path, relPath, name, content, modified, created }`
   for each text note.
2. The frontend caches that corpus in Zustand, keyed by vault path. It is loaded
   lazily on the first search, refreshed after `refreshTree`, and the active
   note's cached content is updated after every save.
3. The query is parsed once per keystroke into a tolerant AST in TypeScript and
   evaluated **in memory** against the cached corpus. Native `RegExp` handles
   regex literals.
4. Results are grouped by document with collapsible file headers, expandable
   multi-line context snippets, highlighted terms, absolute character offsets
   and 1-based line numbers. A query explainer lists each parsed token with its
   plain-English meaning.

### Why not SQLite FTS or a Rust inverted index?

- Workspace has no database and adding one would change the "notes are plain
  files" guarantee and packaging.
- A Rust `regex` dependency is not available in the offline build cache; native
  browser `RegExp` is already there and avoids adding a large crate.
- At ~5,000 notes the corpus is typically a few megabytes of text. Loading it
  once and scanning it with short-circuiting boolean evaluation is faster and
  much simpler than an FTS5 + post-filter pipeline, while still feeling instant
  with the 180 ms input debounce.
- The same AST is used for the query explainer, so the UI and the engine can
  never disagree.

### When to revisit

If a vault grows past roughly 50,000 notes or very large files, move to an
incremental inverted index (term → doc/line/section postings) built in Rust and
queried with the same AST. The AST and result shapes in `src/lib/search.ts` are
independent of the execution layer, so only `runSearch` would be replaced.

## Data flow

```text
typed query
   │
   ├─ parseQuery() ──► AST + issues + plain-English explanation
   │
   └─ runSearch(query, corpus, options)
          │  ensureSearchCorpus() ──► invoke("search_corpus") ──► Rust vault walk
          │
          ├─ prepareDoc(): lines, sections, frontmatter properties, tags
          ├─ evaluateNode(): AND / OR / NOT / scoped terms / regex
          ├─ buildHits(): snippets + offsets + highlight ranges
          └─ sortGroups(): relevance | title | modified | created
```

## Query grammar

Precedence, highest to lowest:

1. Parentheses and scoped groups: `line:(a b)`, `section:(a b)`
2. Negation: `-term`
3. Implicit `AND` between adjacent terms
4. `OR`

Tokens:

| Form | Meaning |
| --- | --- |
| `alpha` | term anywhere in the note |
| `"exact phrase"` | exact phrase |
| `OR` (uppercase only) | boolean OR |
| `-archive` | exclude matches |
| `file:` / `title:` | title or filename |
| `path:` | folder/category hierarchy |
| `tag:` | frontmatter tags or inline `#tags` |
| `content:` | body only |
| `line:(a b)` | all terms on one line |
| `section:(a b)` | all terms under one Markdown heading |
| `task:` / `task-todo:` / `task-done:` | checkbox lines, optionally with a term |
| `[key:value]` | frontmatter/custom property |
| `/\d{4}-\d{2}-\d{2}/` | regex literal (optional flags) |

Malformed input is never thrown: unclosed quotes, parentheses, properties, and
dangling negation produce `ParseIssue` entries and the parser keeps the partial
AST so search continues to work while typing.

## Scoring

Each match gets a weight: title 7, tag 6, property 5, line/section/task 4,
path 3, plain content 2; regex and quoted phrases add 1. A document's score is
the sum of its matching terms plus a small bonus per snippet. Sorting can use
that score, title, last-modified time, or created time.

## Result shape

`SearchGroup` contains document identity, score, and `SearchHit[]`. Each hit has
a 1-based line number, absolute start/end character offsets in the note, a
flattened snippet string, and highlight ranges relative to that snippet. The UI
uses the offsets to jump to a line and the ranges to render `<mark>` spans.

## Files

| File | Role |
| --- | --- |
| `src/lib/search.ts` | tokenizer, AST parser, explainer, evaluator, snippets, sorting, `expandHit()` |
| `src-tauri/src/lib.rs` | `search_corpus` command (safe vault read) |
| `src/state/workspace.ts` | corpus cache, debounced search actions, sort/case state |
| `src/components/Sidebar.tsx` | search UI, collapsible groups, context toggle, term chips, highlighting |
| `tests/search.test.ts` | 18 unit tests for parser, scopes, malformed input, context, sorting |

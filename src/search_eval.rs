use crate::markdown;
use crate::models::{Note, SearchGroup, SearchHit};
use crate::search::QueryNode;
use regex::RegexBuilder;

#[derive(Debug, Clone, Default)]
pub struct SearchOptions {
    pub case_sensitive: bool,
}

pub fn run_search(
    query: &str,
    notes: &[Note],
    options: &SearchOptions,
) -> Vec<SearchGroup> {
    let ast = crate::search::parse_query(query);
    let mut groups = Vec::new();

    for note in notes {
        if let Some(group) = evaluate_note(&ast, note, options) {
            groups.push(group);
        }
    }

    // Sort by score descending
    groups.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
    groups
}

fn evaluate_note(
    ast: &QueryNode,
    note: &Note,
    options: &SearchOptions,
) -> Option<SearchGroup> {
    let (fm, body) = markdown::parse_frontmatter(&note.content);
    let lower_body = body.to_lowercase();
    let lower_name = note.name.to_lowercase();
    let lower_path = note.rel_path.to_lowercase();

    if !matches_node(ast, note, &body, &lower_body, &lower_name, &lower_path, fm.as_ref(), options)
    {
        return None;
    }

    let hits = build_hits(ast, note, &body, fm.as_ref(), options);
    let score = hits.len() as f64 * 2.0 + 10.0;

    Some(SearchGroup {
        path: note.path.clone(),
        name: note.name.clone(),
        score,
        hits,
    })
}

fn matches_node(
    node: &QueryNode,
    note: &Note,
    body: &str,
    lower_body: &str,
    lower_name: &str,
    lower_path: &str,
    fm: Option<&crate::models::Frontmatter>,
    options: &SearchOptions,
) -> bool {
    match node {
        QueryNode::Term(t) => {
            let needle = if options.case_sensitive { t.clone() } else { t.to_lowercase() };
            let haystack = if options.case_sensitive { body } else { lower_body };
            haystack.contains(&needle)
        }
        QueryNode::Phrase(p) => {
            let needle = if options.case_sensitive { p.clone() } else { p.to_lowercase() };
            let haystack = if options.case_sensitive { body } else { lower_body };
            haystack.contains(&needle)
        }
        QueryNode::Regex(pat, flags) => {
            let mut builder = RegexBuilder::new(pat);
            builder.case_insensitive(!options.case_sensitive && !flags.contains('i') == false);
            if flags.contains('i') {
                builder.case_insensitive(true);
            }
            if let Ok(re) = builder.build() {
                re.is_match(body)
            } else {
                false
            }
        }
        QueryNode::File(t) | QueryNode::Title(t) => {
            let needle = if options.case_sensitive { t.clone() } else { t.to_lowercase() };
            let haystack = if options.case_sensitive { &note.name } else { lower_name };
            haystack.contains(&needle)
        }
        QueryNode::Path(t) => {
            let needle = if options.case_sensitive { t.clone() } else { t.to_lowercase() };
            let haystack = if options.case_sensitive { &note.rel_path } else { lower_path };
            haystack.contains(&needle)
        }
        QueryNode::Tag(t) => {
            let tags = markdown::parse_tags(body);
            if let Some(fm) = fm {
                if let Some(fm_tags) = &fm.tags {
                    for ft in fm_tags {
                        if ft.eq_ignore_ascii_case(t) {
                            return true;
                        }
                    }
                }
            }
            tags.iter().any(|tag| tag.eq_ignore_ascii_case(t))
        }
        QueryNode::Content(t) => {
            let needle = if options.case_sensitive { t.clone() } else { t.to_lowercase() };
            let haystack = if options.case_sensitive { body } else { lower_body };
            haystack.contains(&needle)
        }
        QueryNode::Property(key, value) => {
            if let Some(fm) = fm {
                if let Some(extra) = fm.extra.get(key) {
                    let s = serde_yaml::to_string(extra).unwrap_or_default();
                    return s.to_lowercase().contains(&value.to_lowercase());
                }
                match key.to_lowercase().as_str() {
                    "title" => return fm.title.as_deref().unwrap_or("").to_lowercase().contains(&value.to_lowercase()),
                    "tags" => return fm.tags.as_ref().map(|ts| ts.iter().any(|t| t.to_lowercase().contains(&value.to_lowercase()))).unwrap_or(false),
                    "aliases" => return fm.aliases.as_ref().map(|as_| as_.iter().any(|a| a.to_lowercase().contains(&value.to_lowercase()))).unwrap_or(false),
                    _ => {}
                }
            }
            false
        }
        QueryNode::Task(term) | QueryNode::TaskTodo(term) => {
            for line in body.lines() {
                let trimmed = line.trim_start();
                if trimmed.starts_with("- [ ]") || trimmed.starts_with("* [ ]") {
                    if let Some(t) = term {
                        if !trimmed.to_lowercase().contains(&t.to_lowercase()) {
                            continue;
                        }
                    }
                    return true;
                }
            }
            false
        }
        QueryNode::TaskDone(term) => {
            for line in body.lines() {
                let trimmed = line.trim_start();
                if trimmed.starts_with("- [x]") || trimmed.starts_with("* [x]") || trimmed.starts_with("- [X]") {
                    if let Some(t) = term {
                        if !trimmed.to_lowercase().contains(&t.to_lowercase()) {
                            continue;
                        }
                    }
                    return true;
                }
            }
            false
        }
        QueryNode::Line(inner) => {
            let inner = &inner[0];
            for line in body.lines() {
                let lower_line = line.to_lowercase();
                if matches_node(inner, note, line, &lower_line, lower_name, lower_path, fm, options) {
                    return true;
                }
            }
            false
        }
        QueryNode::Section(inner) => {
            let inner = &inner[0];
            let mut current_section = String::new();
            for line in body.lines() {
                if line.starts_with('#') {
                    current_section = line.to_string();
                }
                let lower_section = current_section.to_lowercase();
                if matches_node(inner, note, &current_section, &lower_section, lower_name, lower_path, fm, options) {
                    if line.to_lowercase().contains(&term_from_node(inner)) {
                        return true;
                    }
                }
            }
            false
        }
        QueryNode::Not(inner) => {
            !matches_node(inner, note, body, lower_body, lower_name, lower_path, fm, options)
        }
        QueryNode::And(a, b) => {
            matches_node(a, note, body, lower_body, lower_name, lower_path, fm, options)
                && matches_node(b, note, body, lower_body, lower_name, lower_path, fm, options)
        }
        QueryNode::Or(a, b) => {
            matches_node(a, note, body, lower_body, lower_name, lower_path, fm, options)
                || matches_node(b, note, body, lower_body, lower_name, lower_path, fm, options)
        }
    }
}

fn term_from_node(node: &QueryNode) -> String {
    match node {
        QueryNode::Term(t) | QueryNode::Phrase(t) | QueryNode::Content(t) => t.to_lowercase(),
        _ => String::new(),
    }
}

fn build_hits(
    ast: &QueryNode,
    _note: &Note,
    body: &str,
    _fm: Option<&crate::models::Frontmatter>,
    options: &SearchOptions,
) -> Vec<SearchHit> {
    let mut hits = Vec::new();
    // Simplified: find the first few matching lines for each term in the AST
    let terms = collect_terms(ast);
    for line in body.lines() {
        let lower_line = line.to_lowercase();
        for term in &terms {
            let needle = if options.case_sensitive { term.clone() } else { term.to_lowercase() };
            let haystack = if options.case_sensitive { line } else { lower_line.as_str() };
            if let Some(idx) = haystack.find(&needle) {
                hits.push(SearchHit {
                    line_number: 0, // Filled below
                    start: idx,
                    end: idx + needle.len(),
                    snippet: line.to_string(),
                    highlight_start: idx,
                    highlight_end: idx + needle.len(),
                });
                break;
            }
        }
        if hits.len() >= 10 {
            break;
        }
    }
    // Assign line numbers
    for (i, hit) in hits.iter_mut().enumerate() {
        hit.line_number = i + 1;
    }
    hits
}

fn collect_terms(node: &QueryNode) -> Vec<String> {
    let mut out = Vec::new();
    match node {
        QueryNode::Term(t) | QueryNode::Phrase(t) | QueryNode::Content(t) => out.push(t.clone()),
        QueryNode::And(a, b) | QueryNode::Or(a, b) => {
            out.extend(collect_terms(a));
            out.extend(collect_terms(b));
        }
        QueryNode::Not(a) => out.extend(collect_terms(a)),
        _ => {}
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Note;

    fn test_note(name: &str, content: &str) -> Note {
        Note {
            path: format!("/vault/{}.md", name),
            rel_path: format!("{}.md", name),
            name: name.to_string(),
            content: content.to_string(),
            modified: None,
            created: None,
        }
    }

    #[test]
    fn finds_plain_terms() {
        let notes = vec![
            test_note("alpha", "This note mentions project alpha."),
            test_note("beta", "Nothing relevant here."),
        ];
        let results = run_search("alpha", &notes, &SearchOptions::default());
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].name, "alpha");
    }

    #[test]
    fn supports_boolean_or() {
        let notes = vec![
            test_note("a", "alpha"),
            test_note("b", "beta"),
            test_note("c", "gamma"),
        ];
        let results = run_search("alpha OR beta", &notes, &SearchOptions::default());
        assert_eq!(results.len(), 2);
    }

    #[test]
    fn supports_negation() {
        let notes = vec![
            test_note("a", "alpha project"),
            test_note("b", "beta archive"),
        ];
        let results = run_search("project -archive", &notes, &SearchOptions::default());
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].name, "a");
    }

    #[test]
    fn searches_tags() {
        let notes = vec![test_note("a", "body #work"), test_note("b", "body #play")];
        let results = run_search("tag:work", &notes, &SearchOptions::default());
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].name, "a");
    }

    #[test]
    fn searches_titles() {
        let notes = vec![test_note("Meeting", "hello"), test_note("Other", "world")];
        let results = run_search("title:meeting", &notes, &SearchOptions::default());
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].name, "Meeting");
    }
}

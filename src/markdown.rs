use crate::models::Frontmatter;
use regex::Regex;
use std::sync::OnceLock;

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct WikiLink {
    pub target: String,
    pub heading: Option<String>,
    pub block_id: Option<String>,
    pub is_embed: bool,
}

/// A single renderable block of a note.
#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    /// 0 paragraph, 1-6 heading, 7 list item, 8 quote, 9 code, 10 rule, 11 task.
    pub kind: i32,
    pub text: String,
    pub level: i32,
    pub checked: bool,
}

/// Parse YAML frontmatter from a Markdown string.
pub fn parse_frontmatter(content: &str) -> (Option<Frontmatter>, String) {
    let bom_len = content.len() - content.trim_start_matches('\u{feff}').len();
    let without_bom = &content[bom_len..];
    let trimmed = without_bom.trim_start();
    if !trimmed.starts_with("---") {
        return (None, content.to_string());
    }

    // Find the closing '---'
    let base = bom_len + (without_bom.len() - trimmed.len());
    let after_open = &trimmed[3..];
    if let Some(end_idx) = after_open.find("\n---") {
        let yaml_block = &after_open[..end_idx];
        let body_start = base + 3 + end_idx + 4; // skip "\n---"
        let body = if body_start < content.len() {
            content[body_start..]
                .trim_start_matches(|c: char| c == '\r' || c == '\n')
                .to_string()
        } else {
            String::new()
        };

        let fm: Option<Frontmatter> = serde_yaml::from_str(yaml_block).ok();
        (fm, body)
    } else {
        (None, content.to_string())
    }
}

/// Extract all wiki links and embeds from a Markdown string.
pub fn parse_wiki_links(content: &str) -> Vec<WikiLink> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"(!?)\[\[([^\]]+)\]\]").unwrap());

    let mut links = Vec::new();
    for cap in re.captures_iter(content) {
        let is_embed = !cap[1].is_empty();
        let inner = &cap[2];

        let mut parts = inner.splitn(2, '|');
        let target_part = parts.next().unwrap_or("").trim();
        let _alias = parts.next(); // display alias if present

        let (target, heading, block_id) = if let Some((note, anchor)) = target_part.split_once('#') {
            if let Some(block) = anchor.strip_prefix('^') {
                (note.trim().to_string(), None, Some(block.trim().to_string()))
            } else {
                (note.trim().to_string(), Some(anchor.trim().to_string()), None)
            }
        } else {
            (target_part.to_string(), None, None)
        };

        links.push(WikiLink {
            target,
            heading,
            block_id,
            is_embed,
        });
    }

    links
}

/// Extract all inline tags (#tag, #nested/tag) from content, ignoring code blocks.
pub fn parse_tags(content: &str) -> Vec<String> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"(?:^|\s)#([A-Za-z0-9_/\-]+)").unwrap());

    let mut tags = Vec::new();
    for cap in re.captures_iter(content) {
        let tag = cap[1].to_string();
        if !tags.contains(&tag) {
            tags.push(tag);
        }
    }
    tags
}

fn heading_from(trimmed: &str) -> Option<(usize, String)> {
    let rest = trimmed.strip_prefix('#')?;
    let level = 1 + rest.chars().take_while(|c| *c == '#').count();
    if level > 6 {
        return None;
    }
    let after_hashes = &trimmed[level..];
    if !(after_hashes.is_empty() || after_hashes.starts_with(' ')) {
        return None;
    }
    let text = trimmed
        .trim_start_matches('#')
        .trim()
        .trim_end_matches('#')
        .trim()
        .to_string();
    if text.is_empty() {
        None
    } else {
        Some((level, text))
    }
}

/// Extract headings together with their zero-based line number (frontmatter offset included).
pub fn parse_headings_with_lines(content: &str) -> Vec<(usize, String, usize)> {
    let (_, body) = parse_frontmatter(content);
    let offset = content.lines().count().saturating_sub(body.lines().count());
    let mut headings = Vec::new();
    let mut in_code = false;

    for (index, line) in body.lines().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") {
            in_code = !in_code;
            continue;
        }
        if in_code {
            continue;
        }
        if let Some((level, text)) = heading_from(trimmed) {
            headings.push((level, text, index + offset));
        }
    }

    headings
}

/// Extract block references (lines ending with ^blockid).
#[allow(dead_code)]
pub fn parse_block_refs(content: &str) -> Vec<String> {
    let mut refs = Vec::new();
    for line in content.lines() {
        let trimmed = line.trim_end();
        if let Some(idx) = trimmed.rfind('^') {
            let candidate = &trimmed[idx + 1..];
            if !candidate.is_empty() && candidate.chars().all(|c| c.is_alphanumeric() || c == '-') {
                refs.push(candidate.to_string());
            }
        }
    }
    refs
}

fn flush_paragraph(blocks: &mut Vec<Block>, paragraph: &mut Vec<String>) {
    if paragraph.is_empty() {
        return;
    }
    blocks.push(Block {
        kind: 0,
        text: paragraph.join(" "),
        level: 0,
        checked: false,
    });
    paragraph.clear();
}

fn is_rule(trimmed: &str) -> bool {
    let mut chars = trimmed.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if first != '-' && first != '*' && first != '_' {
        return false;
    }
    trimmed.len() >= 3 && trimmed.chars().all(|c| c == first || c == ' ')
}

fn parse_task(trimmed: &str) -> Option<(bool, String)> {
    let rest = trimmed
        .strip_prefix("- ")
        .or_else(|| trimmed.strip_prefix("* "))
        .or_else(|| trimmed.strip_prefix("+ "))?;
    let lower = rest.to_ascii_lowercase();
    if lower.starts_with("[ ]") {
        Some((false, rest[3..].trim_start().to_string()))
    } else if lower.starts_with("[x]") {
        Some((true, rest[3..].trim_start().to_string()))
    } else {
        None
    }
}

fn is_list_item(trimmed: &str) -> bool {
    if trimmed.starts_with("- ") || trimmed.starts_with("* ") || trimmed.starts_with("+ ") {
        return true;
    }
    let digits: String = trimmed.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        return false;
    }
    let rest = &trimmed[digits.len()..];
    rest.starts_with(". ") || rest.starts_with(") ")
}

/// Parse Markdown into blocks for native rendering.
pub fn parse_blocks(content: &str) -> Vec<Block> {
    let (_, body) = parse_frontmatter(content);
    let mut blocks = Vec::new();
    let mut paragraph = Vec::new();
    let mut in_code = false;
    let mut code = String::new();

    for raw in body.lines() {
        let line = raw.trim_end();
        let trimmed = line.trim_start();

        if trimmed.starts_with("```") {
            if in_code {
                blocks.push(Block {
                    kind: 9,
                    text: std::mem::take(&mut code),
                    level: 0,
                    checked: false,
                });
                in_code = false;
            } else {
                flush_paragraph(&mut blocks, &mut paragraph);
                in_code = true;
            }
            continue;
        }

        if in_code {
            code.push_str(line);
            code.push('\n');
            continue;
        }

        if trimmed.is_empty() {
            flush_paragraph(&mut blocks, &mut paragraph);
            continue;
        }

        if is_rule(trimmed) {
            flush_paragraph(&mut blocks, &mut paragraph);
            blocks.push(Block {
                kind: 10,
                text: String::new(),
                level: 0,
                checked: false,
            });
            continue;
        }

        if let Some((level, text)) = heading_from(trimmed) {
            flush_paragraph(&mut blocks, &mut paragraph);
            blocks.push(Block {
                kind: level as i32,
                text,
                level: level as i32,
                checked: false,
            });
            continue;
        }

        if let Some((checked, text)) = parse_task(trimmed) {
            flush_paragraph(&mut blocks, &mut paragraph);
            blocks.push(Block {
                kind: 11,
                text,
                level: if checked { 1 } else { 0 },
                checked,
            });
            continue;
        }

        if is_list_item(trimmed) {
            flush_paragraph(&mut blocks, &mut paragraph);
            blocks.push(Block {
                kind: 7,
                text: trimmed.to_string(),
                level: 0,
                checked: false,
            });
            continue;
        }

        if let Some(rest) = trimmed.strip_prefix('>') {
            flush_paragraph(&mut blocks, &mut paragraph);
            let rest = rest.strip_prefix(' ').unwrap_or(rest);
            blocks.push(Block {
                kind: 8,
                text: rest.to_string(),
                level: 0,
                checked: false,
            });
            continue;
        }

        paragraph.push(trimmed.to_string());
    }

    flush_paragraph(&mut blocks, &mut paragraph);
    if in_code && !code.is_empty() {
        blocks.push(Block {
            kind: 9,
            text: code,
            level: 0,
            checked: false,
        });
    }

    blocks
}

fn yaml_value_to_string(value: &serde_yaml::Value) -> String {
    match value {
        serde_yaml::Value::Null => String::new(),
        serde_yaml::Value::Bool(b) => b.to_string(),
        serde_yaml::Value::Number(n) => n.to_string(),
        serde_yaml::Value::String(s) => s.clone(),
        serde_yaml::Value::Sequence(seq) => seq
            .iter()
            .map(yaml_value_to_string)
            .collect::<Vec<_>>()
            .join(", "),
        other => serde_yaml::to_string(other)
            .unwrap_or_default()
            .replace('\n', " ")
            .trim()
            .to_string(),
    }
}

/// Read the YAML frontmatter into displayable key/value rows.
pub fn parse_properties(content: &str) -> Vec<(String, String)> {
    let trimmed = content.trim_start_matches('\u{feff}').trim_start();
    if !trimmed.starts_with("---") {
        return Vec::new();
    }
    let after_open = &trimmed[3..];
    let Some(end) = after_open.find("\n---") else {
        return Vec::new();
    };
    let yaml = &after_open[..end];
    let Ok(value) = serde_yaml::from_str::<serde_yaml::Value>(yaml) else {
        return Vec::new();
    };
    let mut rows = Vec::new();
    if let serde_yaml::Value::Mapping(map) = value {
        for (key, value) in map {
            let key = match key {
                serde_yaml::Value::String(s) => s,
                other => format!("{other:?}"),
            };
            rows.push((key, yaml_value_to_string(&value)));
        }
    }
    rows
}

/// Convert Obsidian wiki links and image embeds into StyledText-friendly Markdown.
pub fn inline_markdown(text: &str) -> String {
    static WIKI: OnceLock<Regex> = OnceLock::new();
    static IMAGE: OnceLock<Regex> = OnceLock::new();

    let wiki = WIKI.get_or_init(|| Regex::new(r"!?\[\[([^\]]+)\]\]").unwrap());
    let image = IMAGE.get_or_init(|| Regex::new(r"!\[([^\]]*)\]\([^)]*\)").unwrap());

    let converted = wiki
        .replace_all(text, |caps: &regex::Captures| {
            let inner = caps[1].trim();
            let (target, label) = match inner.split_once('|') {
                Some((target, label)) => (target.trim(), label.trim()),
                None => (inner, inner),
            };
            let destination = target.replace(' ', "%20");
            format!("[{label}](wiki:{destination})")
        })
        .to_string();

    image.replace_all(&converted, "$1").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_frontmatter() {
        let content = "---\ntitle: Hello\naliases: [One, Two]\ntags: [a, b]\n---\nBody here";
        let (fm, body) = parse_frontmatter(content);
        let fm = fm.unwrap();
        assert_eq!(fm.title.as_deref(), Some("Hello"));
        assert_eq!(fm.aliases.as_ref().unwrap().len(), 2);
        assert_eq!(body.trim(), "Body here");
    }

    #[test]
    fn parses_wiki_links() {
        let content = "See [[Note]] and ![[Embed]] and [[Note#Heading]] and [[Note#^block]]";
        let links = parse_wiki_links(content);
        assert_eq!(links.len(), 4);
        assert_eq!(links[0].target, "Note");
        assert!(links[1].is_embed);
        assert_eq!(links[2].heading.as_deref(), Some("Heading"));
        assert_eq!(links[3].block_id.as_deref(), Some("block"));
    }

    #[test]
    fn parses_tags() {
        let content = "Some #work and #nested/tag here";
        let tags = parse_tags(content);
        assert!(tags.contains(&"work".to_string()));
        assert!(tags.contains(&"nested/tag".to_string()));
    }

    #[test]
    fn parses_blocks_with_kinds() {
        let content = "---\ntitle: X\n---\n# Hello\n\nA paragraph\nthat continues.\n\n- item\n1. second\n- [x] done\n\n> quote\n\n```rust\nfn main() {}\n```\n\n---";
        let blocks = parse_blocks(content);
        let kinds: Vec<i32> = blocks.iter().map(|b| b.kind).collect();
        assert_eq!(kinds, vec![1, 0, 7, 7, 11, 8, 9, 10]);
        assert_eq!(blocks[1].text, "A paragraph that continues.");
        assert_eq!(blocks[2].text, "- item");
        assert_eq!(blocks[3].text, "1. second");
        assert!(blocks[4].checked);
        assert_eq!(blocks[4].text, "done");
        assert_eq!(blocks[6].text.trim(), "fn main() {}");
    }

    #[test]
    fn parses_properties() {
        let content = "---\ntitle: Hello\ntags: [a, b]\ndraft: true\n---\nbody";
        let props = parse_properties(content);
        assert!(props.iter().any(|(k, v)| k == "title" && v == "Hello"));
        assert!(props.iter().any(|(k, v)| k == "tags" && v == "a, b"));
        assert!(props.iter().any(|(k, v)| k == "draft" && v == "true"));
    }

    #[test]
    fn converts_wiki_links_for_preview() {
        let out = inline_markdown("See [[My Note|the note]] and ![[Image.png]]");
        assert!(out.contains("[the note](wiki:My%20Note)"));
        assert!(out.contains("[Image.png](wiki:Image.png)"));
    }

    #[test]
    fn ignores_hashtags_as_headings() {
        let blocks = parse_blocks("#spark\n\n# Real heading");
        let kinds: Vec<i32> = blocks.iter().map(|block| block.kind).collect();
        assert_eq!(kinds, vec![0, 1]);
        assert_eq!(blocks[0].text, "#spark");

        let headings = parse_headings_with_lines("#spark\n\n# Real heading");
        assert_eq!(headings.len(), 1);
        assert_eq!(headings[0].1, "Real heading");
    }

    #[test]
    fn handles_bom_before_frontmatter() {
        let content = "\u{feff}---\ntitle: Hi\ntags: [a]\n---\nBody";
        let (frontmatter, body) = parse_frontmatter(content);
        assert_eq!(frontmatter.unwrap().title.as_deref(), Some("Hi"));
        assert_eq!(body, "Body");
    }
}

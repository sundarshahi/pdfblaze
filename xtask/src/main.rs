//! Tasks of the repository, run with `cargo xtask TASK`:
//!
//!     cargo xtask check-docs [REPOSITORY]
//!
//! `check-docs` checks the documentation in docs/, which github.com/sundarshahi/pdfblaze/docs
//! renders from this repository:
//!
//! - docs/nav.yml has one entry per Markdown file in docs/, in the line format the website reads
//!   (see the comment at the top of nav.yml), with known fields and short search engine texts;
//! - links between the pages lead to pages and headings that exist, and links to other files of
//!   the repository to files that exist.
//!
//! Heading anchors are made as GitHub and the website make them: the text of the heading in lower
//! case, without punctuation except hyphens and underscores, spaces replaced by hyphens, and "-1",
//! "-2" … for repeated headings.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn main() -> ExitCode {
    if std::env::args().nth(1).as_deref() != Some("check-docs") {
        eprintln!("usage: cargo xtask check-docs [REPOSITORY]");
        return ExitCode::from(2);
    }
    // The repository, or another checkout of it.
    let root = std::env::args().nth(2).map_or_else(
        || {
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .parent()
                .expect("the repository")
                .to_owned()
        },
        PathBuf::from,
    );
    match check_docs(&root) {
        Ok(pages) => {
            println!("{pages} pages in docs/nav.yml, links between them resolve.");
            ExitCode::SUCCESS
        }
        Err(errors) => {
            eprintln!("{}", errors.join("\n"));
            ExitCode::FAILURE
        }
    }
}

/// An entry of docs/nav.yml.
struct Entry {
    line: usize,
    page: String,
    title: String,
    fields: Vec<(String, String)>,
}

impl Entry {
    fn field(&self, name: &str) -> Option<&str> {
        self.fields
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }
}

/// Checks docs/ below `root`: the number of pages, or the errors.
fn check_docs(root: &Path) -> Result<usize, Vec<String>> {
    let docs = root.join("docs");
    let mut errors = Vec::new();

    // The pages: every Markdown file below docs/, by its path without .md ("adr/README").
    let mut files = Vec::new();
    markdown_files(&docs, &mut files);
    let mut pages: Vec<String> = files
        .iter()
        .filter_map(|file| {
            let relative = file.strip_prefix(&docs).ok()?.to_str()?.replace('\\', "/");
            Some(relative.strip_suffix(".md")?.to_owned())
        })
        .collect();
    pages.sort();

    let source = std::fs::read_to_string(docs.join("nav.yml")).unwrap_or_else(|_| {
        errors.push("docs/nav.yml is missing".to_owned());
        String::new()
    });
    let mut entries = Vec::new();
    for (index, line) in source.split('\n').enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        match parse_entry(line) {
            Some((page, title, fields)) => entries.push(Entry {
                line: index + 1,
                page,
                title,
                fields,
            }),
            None => errors.push(format!(
                "docs/nav.yml:{}: not in the form \"- {{ page: …, title: …, field: value, … }}\"",
                index + 1
            )),
        }
    }
    check_nav(&pages, &entries, &mut errors);
    check_links(root, &pages, &mut errors);

    if errors.is_empty() {
        Ok(pages.len())
    } else {
        Err(errors)
    }
}

fn markdown_files(directory: &Path, files: &mut Vec<PathBuf>) {
    let Ok(read) = std::fs::read_dir(directory) else {
        return;
    };
    for entry in read.flatten() {
        let path = entry.path();
        if path.is_dir() {
            markdown_files(&path, files);
        } else if path.extension().is_some_and(|extension| extension == "md") {
            files.push(path);
        }
    }
}

/// `- { page: PAGE, title: VALUE, KEY: VALUE, … }`, where a value is a JSON string or text
/// without `,`, `}` and `"`.
/// The page, the title and the other fields of an entry.
type Parsed = (String, String, Vec<(String, String)>);

fn parse_entry(line: &str) -> Option<Parsed> {
    let mut rest = line.strip_prefix("- { page: ")?.strip_suffix(" }")?;
    let end = rest.find(", title: ")?;
    let page = &rest[..end];
    if page.is_empty()
        || !page
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '/' || c == '-')
    {
        return None;
    }
    rest = &rest[end + ", title: ".len()..];
    let (title, mut rest) = parse_value(rest)?;
    let mut fields = Vec::new();
    while !rest.is_empty() {
        rest = rest.strip_prefix(", ")?;
        let colon = rest.find(": ")?;
        let key = &rest[..colon];
        if key.is_empty() || !key.chars().all(|c| c.is_alphanumeric() || c == '_') {
            return None;
        }
        let (value, after) = parse_value(&rest[colon + 2..])?;
        fields.push((key.to_owned(), value));
        rest = after;
    }
    Some((page.to_owned(), title, fields))
}

/// A value at the start of `text` and the text after it.
fn parse_value(text: &str) -> Option<(String, &str)> {
    if text.starts_with('"') {
        let mut escaped = false;
        for (index, c) in text.char_indices().skip(1) {
            match c {
                '\\' if !escaped => escaped = true,
                '"' if !escaped => {
                    let value = serde_json::from_str(&text[..=index]).ok()?;
                    return Some((value, &text[index + 1..]));
                }
                _ => escaped = false,
            }
        }
        None
    } else {
        let end = text.find([',', '}', '"']).unwrap_or(text.len());
        let value = text[..end].trim();
        (!value.is_empty()).then(|| (value.to_owned(), &text[end..]))
    }
}

fn check_nav(pages: &[String], entries: &[Entry], errors: &mut Vec<String>) {
    let listed: Vec<&str> = entries.iter().map(|entry| entry.page.as_str()).collect();
    for page in pages {
        if !listed.contains(&page.as_str()) {
            errors.push(format!("docs/{page}.md has no entry in docs/nav.yml"));
        }
    }
    for page in &listed {
        if !pages.iter().any(|known| known == page) {
            errors.push(format!(
                "docs/nav.yml lists {page}, but docs/{page}.md does not exist"
            ));
        }
    }
    for (index, page) in listed.iter().enumerate() {
        if listed[..index].contains(page) {
            errors.push(format!("docs/nav.yml lists {page} twice"));
        }
    }
    if listed.first() != Some(&"README") {
        errors.push("docs/nav.yml must start with README, the page of /docs".to_owned());
    }

    let titles: Vec<&str> = entries.iter().map(|entry| entry.title.as_str()).collect();
    for (index, title) in titles.iter().enumerate() {
        if titles[..index].contains(title) {
            errors.push(format!("docs/nav.yml has the title \"{title}\" twice"));
        }
    }
    let mut groups: Vec<&str> = Vec::new();
    for entry in entries {
        let at = format!("docs/nav.yml:{} ({})", entry.line, entry.page);
        for (field, _) in &entry.fields {
            if !["group", "parent", "optional", "seo", "description"].contains(&field.as_str()) {
                errors.push(format!("{at}: unknown field {field}"));
            }
        }
        match entry.field("group") {
            None => errors.push(format!("{at}: no group")),
            Some(group) => {
                if groups.last() != Some(&group) {
                    if groups.contains(&group) {
                        errors.push(format!(
                            "{at}: the pages of the group {group} must follow each other"
                        ));
                    }
                    groups.push(group);
                }
            }
        }
        if let Some(parent) = entry.field("parent")
            && !titles.contains(&parent)
        {
            errors.push(format!("{at}: no page has the parent's title \"{parent}\""));
        }
        if entry.field("optional").is_some_and(|optional| optional != "true") {
            errors.push(format!("{at}: optional is either true or left out"));
        }
        if entry.field("seo").is_some_and(|seo| seo.chars().count() > 60) {
            errors.push(format!("{at}: seo is longer than 60 characters"));
        }
        if let Some(description) = entry.field("description") {
            let length = description.chars().count();
            if !(70..=160).contains(&length) {
                errors.push(format!(
                    "{at}: description should have 70 to 160 characters, not {length}"
                ));
            }
        }
    }
}

/// Markdown without fenced code blocks: a fence of three or more backticks or tildes, up to a
/// line of the same fence (a fence never closed stays).
fn without_fences(markdown: &str) -> String {
    let lines: Vec<&str> = markdown.split('\n').collect();
    let mut kept = Vec::with_capacity(lines.len());
    let mut index = 0;
    while index < lines.len() {
        let line = lines[index];
        if let Some(fence) = fence_of(line) {
            let close = lines[index + 1..].iter().position(|other| {
                other
                    .trim_start_matches([' ', '\t'])
                    .trim_end_matches([' ', '\t'])
                    == fence
            });
            if let Some(close) = close {
                kept.push("");
                index += close + 2;
                continue;
            }
        }
        kept.push(line);
        index += 1;
    }
    kept.join("\n")
}

/// The fence that `line` opens, if it opens one.
fn fence_of(line: &str) -> Option<&str> {
    let text = line.trim_start_matches([' ', '\t']);
    let mark = text.chars().next().filter(|&c| c == '`' || c == '~')?;
    let length = text.chars().take_while(|&c| c == mark).count();
    (length >= 3).then(|| &text[..length])
}

/// Markdown without fenced code blocks and code spans, so that examples are not taken for links.
fn prose(markdown: &str) -> String {
    let markdown = without_fences(markdown);
    let mut out = String::with_capacity(markdown.len());
    let mut rest = markdown.as_str();
    while let Some(start) = rest.find('`') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        match after.find(['`', '\n']) {
            Some(end) if after.as_bytes()[end] == b'`' => rest = &after[end + 1..],
            _ => {
                out.push('`');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// The anchors of the headings of a Markdown file, as GitHub and the website make them.
fn anchors(markdown: &str) -> Vec<String> {
    let mut anchors = Vec::new();
    let mut seen: HashMap<String, usize> = HashMap::new();
    for line in without_fences(markdown).split('\n') {
        let hashes = line.chars().take_while(|&c| c == '#').count();
        let after = &line[hashes..];
        if !(1..=6).contains(&hashes) || !after.starts_with([' ', '\t']) {
            continue;
        }
        let heading = after
            .trim_end_matches([' ', '\t'])
            .trim_end_matches('#')
            .trim_matches([' ', '\t']);
        if heading.is_empty() {
            continue;
        }
        let text = emphasis_text(&code_text(&link_text(heading)));
        let id: String = text
            .trim()
            .to_lowercase()
            .chars()
            .filter(|&c| c.is_alphanumeric() || c == '_' || c == '-' || c == ' ')
            .map(|c| if c == ' ' { '-' } else { c })
            .collect();
        let count = seen.entry(id.clone()).or_insert(0);
        anchors.push(if *count == 0 { id } else { format!("{id}-{count}") });
        *count += 1;
    }
    anchors
}

/// `[text](target)` and `![text](target)` as their text.
fn link_text(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(open) = rest.find('[') {
        let label = &rest[open + 1..];
        let parsed = label.find(']').and_then(|close| {
            let after = label[close + 1..].strip_prefix('(')?;
            let end = after.find(')')?;
            Some((close, &after[end + 1..]))
        });
        if let Some((close, after)) = parsed {
            let before = &rest[..open];
            out.push_str(before.strip_suffix('!').unwrap_or(before));
            out.push_str(&label[..close]);
            rest = after;
        } else {
            out.push_str(&rest[..=open]);
            rest = label;
        }
    }
    out.push_str(rest);
    out
}

/// `` `code` `` as its text.
fn code_text(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(open) = rest.find('`') {
        let after = &rest[open + 1..];
        match after.find('`') {
            Some(close) => {
                out.push_str(&rest[..open]);
                out.push_str(&after[..close]);
                rest = &after[close + 1..];
            }
            None => break,
        }
    }
    out.push_str(rest);
    out
}

/// `**strong**` and `*emphasis*` as their text.
fn emphasis_text(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(open) = rest.find('*') {
        let (marker, after) = if rest[open..].starts_with("**") {
            ("**", &rest[open + 2..])
        } else {
            ("*", &rest[open + 1..])
        };
        match after.find('*') {
            Some(close) if close > 0 && after[close..].starts_with(marker) => {
                out.push_str(&rest[..open]);
                out.push_str(&after[..close]);
                rest = &after[close + marker.len()..];
            }
            _ => {
                out.push_str(&rest[..=open]);
                rest = &rest[open + 1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// The targets of the links of a page: `[text](target)`, also with the text over several lines,
/// and `href="target"`.
fn link_targets(markdown: &str) -> Vec<String> {
    let mut targets = Vec::new();
    for (index, _) in markdown.match_indices("](") {
        let rest = markdown[index + 2..].trim_start();
        let rest = rest.strip_prefix('<').unwrap_or(rest);
        let end = rest
            .find(|c: char| c == ')' || c == '>' || c.is_whitespace())
            .unwrap_or(rest.len());
        if end == 0 {
            continue;
        }
        let mut after = rest[end..].strip_prefix('>').unwrap_or(&rest[end..]);
        let trimmed = after.trim_start();
        if trimmed.len() < after.len() && trimmed.starts_with('"') {
            match trimmed[1..].find('"') {
                Some(close) => after = &trimmed[close + 2..],
                None => continue,
            }
        }
        if after.trim_start().starts_with(')') {
            targets.push(rest[..end].to_owned());
        }
    }
    for (index, _) in markdown.match_indices("href=\"") {
        let word_before = markdown[..index]
            .chars()
            .next_back()
            .is_some_and(|c| c.is_alphanumeric() || c == '_');
        let rest = &markdown[index + "href=\"".len()..];
        if let Some(end) = rest.find('"')
            && !word_before
            && end > 0
        {
            targets.push(rest[..end].to_owned());
        }
    }
    targets
}

/// Whether a link leads out of the repository: a URL with a scheme, or `//host`.
fn is_external(target: &str) -> bool {
    if target.starts_with("//") {
        return true;
    }
    let Some(colon) = target.find(':') else {
        return false;
    };
    let scheme = &target[..colon];
    scheme.starts_with(|c: char| c.is_ascii_alphabetic())
        && scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'))
}

/// `%XX` decoded, as PHP's `rawurldecode`.
fn percent_decoded(path: &str) -> String {
    let bytes = path.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let hex = |at: usize| bytes.get(at).and_then(|&b| (b as char).to_digit(16));
        match (bytes[index], hex(index + 1), hex(index + 2)) {
            (b'%', Some(high), Some(low)) => {
                out.push((high * 16 + low) as u8);
                index += 3;
            }
            (byte, _, _) => {
                out.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A path relative to the repository, with "." and ".." resolved; `None` if it leaves the
/// repository.
fn normalize(path: &str) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            ".." => {
                parts.pop()?;
            }
            "." | "" => {}
            part => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

fn check_links(root: &Path, pages: &[String], errors: &mut Vec<String>) {
    let mut anchor_cache: HashMap<String, BTreeSet<String>> = HashMap::new();
    for page in pages {
        let file = format!("docs/{page}.md");
        let markdown = prose(&std::fs::read_to_string(root.join(&file)).unwrap_or_default());
        for target in link_targets(&markdown) {
            if is_external(&target) {
                continue;
            }
            let (path, anchor) = target.split_once('#').unwrap_or((target.as_str(), ""));
            let directory = file.rsplit_once('/').map_or("", |(directory, _)| directory);
            let resolved = if path.is_empty() {
                Some(file.clone())
            } else {
                normalize(&format!("{directory}/{}", percent_decoded(path)))
            };
            let Some(mut resolved) = resolved.filter(|resolved| root.join(resolved).exists()) else {
                errors.push(format!(
                    "{file}: the link {target} leads to a file that does not exist"
                ));
                continue;
            };
            if root.join(&resolved).is_dir() {
                if format!("{resolved}/").starts_with("docs/")
                    && !root.join(&resolved).join("README.md").is_file()
                {
                    errors.push(format!(
                        "{file}: the link {target} leads to a folder of docs/ without a README.md"
                    ));
                }
                resolved.push_str("/README.md");
                if !root.join(&resolved).is_file() {
                    continue;
                }
            }
            if !anchor.is_empty()
                && Path::new(&resolved)
                    .extension()
                    .is_some_and(|extension| extension == "md")
            {
                let known = anchor_cache.entry(resolved.clone()).or_insert_with(|| {
                    anchors(&std::fs::read_to_string(root.join(&resolved)).unwrap_or_default())
                        .into_iter()
                        .collect()
                });
                if !known.contains(anchor) {
                    errors.push(format!(
                        "{file}: the link {target} leads to a heading that does not exist"
                    ));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_entries_of_the_navigation() {
        let (page, title, fields) = parse_entry(
            r#"- { page: adr/README, title: "Decisions, \"ADR\"", group: Project, seo: plain text }"#,
        )
        .expect("an entry");
        assert_eq!(page, "adr/README");
        assert_eq!(title, "Decisions, \"ADR\"");
        assert_eq!(
            fields,
            [
                ("group".to_owned(), "Project".to_owned()),
                ("seo".to_owned(), "plain text".to_owned())
            ]
        );
        assert!(parse_entry("- { page: x, title: a, b }").is_none());
        assert!(parse_entry("- page: x").is_none());
    }

    #[test]
    fn makes_anchors_as_github_does() {
        let markdown = "# The `pdfblaze` CLI\n## [Links](x.md) and **bold**, too!\n```\n# not a heading\n```\n## Again\n## Again\n### Ünïcode ä_b\n";
        assert_eq!(
            anchors(markdown),
            [
                "the-pdfblaze-cli",
                "links-and-bold-too",
                "again",
                "again-1",
                "ünïcode-ä_b"
            ]
        );
    }

    #[test]
    fn finds_links_outside_code() {
        let markdown = "See [a](a.md#x), [b](\n  <b.md> \"title\"), [no](<b c.md>), `[c](c.md)` and <a href=\"d.md\">d</a>.\n```\n[e](e.md)\n```\n";
        assert_eq!(link_targets(&prose(markdown)), ["a.md#x", "b.md", "d.md"]);
        assert!(is_external("https://example.com") && is_external("mailto:x") && is_external("//cdn"));
        assert!(!is_external("guide.md#a:b"));
        assert_eq!(normalize("docs/../README.md").as_deref(), Some("README.md"));
        assert_eq!(normalize("docs/../../x"), None);
        assert_eq!(percent_decoded("a%20b%zz"), "a b%zz");
    }
}

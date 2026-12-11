//! Turn the streamed document into native layout blocks. Inline styling is handled by Bern Text.
use assistant_protocol::assistant::{BlockKind, Cell, MarkdownBlock, TableRow};
use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};

fn web_url(url: &str) -> bool {
    (url.starts_with("https://") || url.starts_with("http://"))
        && !url
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || matches!(c, '<' | '>' | '\\'))
}

fn destination(url: &str) -> String {
    url.replace('(', "%28").replace(')', "%29")
}

pub(super) fn link(text: &str, url: &str) -> String {
    let label = escape(text);
    if web_url(url) {
        format!("[{label}]({})", destination(url))
    } else {
        label
    }
}

fn escape(source: &str) -> String {
    let mut result = String::with_capacity(source.len());
    for c in source.chars() {
        if matches!(c, '\\' | '*' | '_' | '`' | '[' | ']' | '~' | '<' | '>') {
            result.push('\\');
        }
        result.push(c);
    }
    result
}

#[derive(Default)]
struct Document {
    blocks: Vec<MarkdownBlock>,
    text: String,
    marker: String,
    quote_depth: usize,
    lists: Vec<Option<u64>>,
    heading: Option<HeadingLevel>,
    code: bool,
    table: Vec<TableRow>,
}

impl Document {
    fn push(&mut self, kind: BlockKind, text: String, rows: Vec<TableRow>) {
        let indent = "  ".repeat(self.lists.len().saturating_sub(1));
        let quote = "│ ".repeat(self.quote_depth);
        let marker = std::mem::take(&mut self.marker);
        self.blocks.push(MarkdownBlock {
            id: self.blocks.len() as i64,
            kind,
            marker: format!("{indent}{quote}{marker}"),
            text,
            rows,
        });
    }

    fn flush(&mut self) {
        let mut text = std::mem::take(&mut self.text);
        if text.is_empty() {
            return;
        }
        let kind = if self.code {
            if text.ends_with('\n') {
                text.pop();
            }
            BlockKind::Code
        } else {
            match self.heading {
                Some(HeadingLevel::H1) => BlockKind::Title,
                Some(HeadingLevel::H2) => BlockKind::Heading,
                Some(_) => BlockKind::Subheading,
                None => BlockKind::Paragraph,
            }
        };
        self.push(kind, text, vec![]);
    }

    fn finish_table(&mut self) {
        let mut rows = std::mem::take(&mut self.table);
        let mut widths = Vec::new();
        for row in &rows {
            widths.resize(widths.len().max(row.cells.len()), 0);
            for (width, cell) in widths.iter_mut().zip(&row.cells) {
                let units: usize = cell
                    .text
                    .chars()
                    .map(|c| if c.is_ascii() { 1 } else { 2 })
                    .sum();
                *width = (*width).max((units as i64 * 8 + 12).clamp(60, 240));
            }
        }
        for row in &mut rows {
            for (cell, width) in row.cells.iter_mut().zip(&widths) {
                cell.width = *width;
            }
        }
        self.push(BlockKind::Table, String::new(), rows);
    }
}

pub(super) fn blocks(source: &str) -> Vec<MarkdownBlock> {
    let mut doc = Document::default();
    // Start offsets allow a resolved reference link to wrap already formatted inline text.
    let mut links = Vec::new();
    for event in Parser::new_ext(
        source,
        Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS,
    ) {
        match event {
            Event::Start(Tag::Heading { level, .. }) => {
                doc.flush();
                doc.heading = Some(level);
            }
            Event::End(TagEnd::Heading(_)) => {
                doc.flush();
                doc.heading = None;
            }
            Event::Start(Tag::List(start)) => {
                doc.flush();
                doc.lists.push(start);
            }
            Event::End(TagEnd::List(_)) => {
                doc.flush();
                doc.lists.pop();
            }
            Event::Start(Tag::Item) => {
                doc.flush();
                doc.marker = match doc.lists.last_mut() {
                    Some(Some(n)) => {
                        let s = format!("{n}.");
                        *n = n.saturating_add(1);
                        s
                    }
                    _ => "•".into(),
                };
            }
            Event::End(TagEnd::Item) => {
                doc.flush();
                doc.marker.clear();
            }
            Event::Start(Tag::BlockQuote(_)) => {
                doc.flush();
                doc.quote_depth += 1;
            }
            Event::End(TagEnd::BlockQuote(_)) => {
                doc.flush();
                doc.quote_depth -= 1;
            }
            Event::Start(Tag::CodeBlock(_)) => {
                doc.flush();
                doc.code = true;
            }
            Event::End(TagEnd::CodeBlock) => {
                doc.flush();
                doc.code = false;
            }
            Event::End(TagEnd::Paragraph | TagEnd::HtmlBlock) => doc.flush(),
            Event::Rule => {
                doc.flush();
                doc.push(BlockKind::Rule, String::new(), vec![]);
            }
            Event::Start(tag @ (Tag::TableHead | Tag::TableRow)) => {
                doc.table.push(TableRow {
                    id: doc.table.len() as i64,
                    header: matches!(tag, Tag::TableHead),
                    cells: vec![],
                });
            }
            Event::End(TagEnd::TableCell) => {
                if let Some(row) = doc.table.last_mut() {
                    row.cells.push(Cell {
                        id: row.cells.len() as i64,
                        width: 0,
                        text: std::mem::take(&mut doc.text),
                    });
                }
            }
            Event::End(TagEnd::Table) => doc.finish_table(),
            Event::Text(s) if doc.code => doc.text.push_str(&s),
            Event::Text(s) | Event::Html(s) | Event::InlineHtml(s) => {
                doc.text.push_str(&escape(&s))
            }
            Event::SoftBreak => doc.text.push(' '),
            Event::HardBreak => doc.text.push('\n'),
            Event::TaskListMarker(checked) => doc.marker = if checked { "☑" } else { "☐" }.into(),
            Event::Code(s) => {
                let longest = s.split(|c| c != '`').map(str::len).max().unwrap_or(0);
                let fence = "`".repeat(longest + 1);
                let pad = if s.starts_with('`')
                    || s.ends_with('`')
                    || (s.starts_with(' ') && s.ends_with(' ') && !s.trim().is_empty())
                {
                    " "
                } else {
                    ""
                };
                doc.text.push_str(&format!("{fence}{pad}{s}{pad}{fence}"));
            }
            Event::Start(Tag::Strong) | Event::End(TagEnd::Strong) => doc.text.push_str("**"),
            Event::Start(Tag::Emphasis) | Event::End(TagEnd::Emphasis) => doc.text.push('*'),
            Event::Start(Tag::Strikethrough) | Event::End(TagEnd::Strikethrough) => {
                doc.text.push_str("~~")
            }
            Event::Start(Tag::Link { dest_url, .. }) => links.push((doc.text.len(), dest_url)),
            Event::End(TagEnd::Link) => {
                if let Some((start, url)) = links.pop() {
                    let label = doc.text.split_off(start);
                    if web_url(&url) {
                        doc.text
                            .push_str(&format!("[{label}]({})", destination(&url)));
                    } else {
                        doc.text.push_str(&label);
                    }
                }
            }
            _ => {}
        }
    }
    doc.flush();
    doc.blocks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commonmark_blocks_keep_structure_during_streaming() {
        let parts = blocks(
            "# Title

> **bold**

2. first
3. second

```rust
let x = \"**literal**\";",
        );
        assert!(matches!(parts[0].kind, BlockKind::Title));
        assert_eq!(parts[1].marker.trim(), "│");
        assert_eq!(parts[1].text, "**bold**");
        assert_eq!((&*parts[2].marker, &*parts[3].marker), ("2.", "3."));
        assert!(matches!(parts[4].kind, BlockKind::Code));
        assert_eq!(parts[4].text, "let x = \"**literal**\";");
    }

    #[test]
    fn tables_links_and_literal_markup_remain_distinct() {
        let source = "| A | B |
|---|---|
| **x** | [ref][r] |

[r]: https://example.org/a(b)

[unsafe](file:///example) and \\*literal\\*";
        let parts = blocks(source);
        let rows = &parts[0].rows;
        assert!(rows[0].header && !rows[1].header);
        assert_eq!(rows[0].cells[1].width, rows[1].cells[1].width);
        assert_eq!(rows[1].cells[1].text, "[ref](https://example.org/a%28b%29)");
        assert_eq!(parts[1].text, "unsafe and \\*literal\\*");
    }
}

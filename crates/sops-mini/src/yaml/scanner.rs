//! Line-oriented scanner for the block-style YAML subset handled by sops-mini.
//!
//! It records where each scalar and comment is, with the path of keys that leads to it, without
//! building a tree: the caller replaces values in place. Supported: block maps and lists (including
//! `- key: value` and `- - item`), plain, quoted and block scalars, comments, empty `{}` / `[]`, an
//! empty root map `{}`, one leading `---`. Refused with `Error::Unsupported`: anchors, aliases, tags,
//! merge keys, complex keys, non-empty flow collections, multi-line plain or quoted scalars, explicit
//! block indentation, several documents, a root that is not a map. The whole text is also checked by
//! `yaml_serde`.

use std::ops::Range;

use yaml_serde::Value;

use super::check;
use super::document::{CommentNode, Document, ScalarNode, ScalarStyle};
use super::number;
use super::scalar::{self, BLANKS, syntax, unsupported};
use crate::Error;
use crate::format::value_type::ClearValue;

/// Scans a YAML document.
pub(crate) fn scan(source: &str) -> Result<Document, Error> {
    let document = Scanner::new(source).run()?;
    refuse_other_line_breaks(source, &document)?;
    // The subset scanner accepts nothing that the YAML parser rejects, or reads differently.
    let parsed = yaml_serde::from_str::<Value>(without_bom(source)).map_err(|error| {
        let line = error.location().map_or(1, |location| location.line());
        syntax(line, "syntax error")
    })?;
    check::same_values(&document, &parsed)?;
    Ok(document)
}

#[derive(Debug, Clone, Copy)]
struct Line<'a> {
    /// 1-based line number.
    number: usize,
    /// Byte offset of the line in the source.
    start: usize,
    /// Line text without the end of line.
    text: &'a str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Map,
    Seq,
}

/// An open block collection.
#[derive(Debug)]
struct Context {
    indent: usize,
    kind: Kind,
    path: Vec<String>,
}

/// A key (`key:`) or list item (`-`) whose value has not been seen yet: a nested block or null.
#[derive(Debug)]
struct Pending {
    indent: usize,
    path: Vec<String>,
    /// A list may start at the same column as its key (`key:\n- item`).
    from_key: bool,
}

struct Scanner<'a> {
    lines: Vec<Line<'a>>,
    source_len: usize,
    source_ends_with_newline: bool,
    index: usize,
    stack: Vec<Context>,
    root_indent: Option<usize>,
    pending: Option<Pending>,
    document: Document,
    /// Full-line comments waiting for the next value, to learn their candidate paths.
    waiting_comments: Vec<usize>,
    previous_path: Vec<String>,
    /// Start of the top-level `sops` entry, and its end once the next top-level key is seen.
    sops: Option<(usize, Option<usize>)>,
    started: bool,
}

impl<'a> Scanner<'a> {
    fn new(source: &'a str) -> Self {
        Self {
            lines: split_lines(source),
            source_len: source.len(),
            source_ends_with_newline: source.ends_with('\n'),
            index: 0,
            stack: Vec::new(),
            root_indent: None,
            pending: None,
            document: Document::default(),
            waiting_comments: Vec::new(),
            previous_path: Vec::new(),
            sops: None,
            started: false,
        }
    }

    fn run(mut self) -> Result<Document, Error> {
        while self.index < self.lines.len() {
            self.line()?;
            self.index += 1;
        }
        if self.root_indent.is_none() {
            return Err(syntax(1, "empty document"));
        }
        self.document.sops = self
            .sops
            .map(|(start, end)| start..end.unwrap_or(self.source_len));
        Ok(self.document)
    }

    fn line(&mut self) -> Result<(), Error> {
        let line = self.lines[self.index];
        let trimmed = line.text.trim_start_matches(' ');
        if trimmed.trim_start_matches('\t').is_empty() {
            return Ok(());
        }
        let indent = line.text.len() - trimmed.len();
        if trimmed.starts_with('\t') {
            return Err(syntax(line.number, "tab in indentation"));
        }
        if trimmed.starts_with('#') {
            self.full_line_comment(line, indent);
            return Ok(());
        }
        if indent == 0 {
            if let Some(after) = trimmed.strip_prefix("---") {
                let after = after.trim_start_matches(BLANKS);
                if self.started {
                    return Err(unsupported("several documents in one file", line.number));
                }
                if !(after.is_empty() || after.starts_with('#')) {
                    return Err(unsupported("content on the `---` line", line.number));
                }
                return Ok(());
            }
            if trimmed.starts_with("...") {
                return Err(unsupported("document end marker `...`", line.number));
            }
            if trimmed.starts_with('%') {
                return Err(unsupported("YAML directive", line.number));
            }
        }
        self.started = true;
        self.content(line, indent)
    }

    /// A line holding a key, a list item or a value.
    fn content(&mut self, line: Line<'a>, indent: usize) -> Result<(), Error> {
        let rest = &line.text[indent..];
        let dash = is_dash(rest);

        if let Some(pending) = self.pending.take() {
            let nested =
                indent > pending.indent || (indent == pending.indent && dash && pending.from_key);
            if nested {
                if dash {
                    self.push(indent, Kind::Seq, pending.path);
                    return self.entry(line, indent);
                }
                if key_at(line, indent)?.is_some() {
                    self.push(indent, Kind::Map, pending.path);
                    return self.entry(line, indent);
                }
                // A value alone on the line after its key.
                return self.value(line, indent, pending.indent, pending.path);
            }
            // Otherwise the pending key had a null value.
        }

        while let Some(top) = self.stack.last() {
            let closes =
                top.indent > indent || (top.indent == indent && top.kind == Kind::Seq && !dash);
            if !closes {
                break;
            }
            self.stack.pop();
        }

        match self.stack.last() {
            None => {
                if self.root_indent.is_some() {
                    return Err(syntax(line.number, "bad indentation"));
                }
                if dash {
                    return Err(unsupported("document root that is a list", line.number));
                }
                // An empty document is written `{}` (what `sops decrypt` prints for it). Any content
                // after it is refused below, as for a second root.
                if is_empty_map(rest) {
                    let end = self
                        .lines
                        .get(self.index + 1)
                        .map_or(self.source_len, |next| next.start);
                    self.root_indent = Some(indent);
                    self.document.empty_root = Some(line.start..end);
                    return Ok(());
                }
                if key_at(line, indent)?.is_none() {
                    return Err(unsupported("document root that is not a map", line.number));
                }
                // The `sops` section is written at the first column, next to the other keys.
                if indent > 0 {
                    return Err(unsupported("indented document root", line.number));
                }
                self.root_indent = Some(indent);
                self.push(indent, Kind::Map, Vec::new());
            }
            Some(top) if top.indent != indent => {
                return Err(syntax(
                    line.number,
                    "bad indentation (multi-line plain scalars are not supported)",
                ));
            }
            Some(top) if top.kind == Kind::Map && dash => {
                return Err(syntax(line.number, "list item where a key was expected"));
            }
            Some(_) => {}
        }
        self.entry(line, indent)
    }

    /// An entry of the collection on top of the stack, starting at `column`.
    fn entry(&mut self, line: Line<'a>, column: usize) -> Result<(), Error> {
        let Some(top) = self.stack.last() else {
            return Err(syntax(line.number, "bad indentation"));
        };
        let (kind, parent_path) = (top.kind, top.path.clone());
        match kind {
            Kind::Seq => {
                let content = skip_blanks(line.text, column + 1);
                let rest = &line.text[content..];
                if rest.is_empty() || rest.starts_with('#') {
                    if rest.starts_with('#') {
                        self.trailing_comment(line, content, &parent_path);
                    }
                    self.pending = Some(Pending {
                        indent: column,
                        path: parent_path,
                        from_key: false,
                    });
                    return Ok(());
                }
                if is_dash(rest) {
                    self.push(content, Kind::Seq, parent_path);
                    return self.entry(line, content);
                }
                if key_at(line, content)?.is_some() {
                    self.push(content, Kind::Map, parent_path);
                    return self.entry(line, content);
                }
                self.value(line, content, column, parent_path)
            }
            Kind::Map => {
                let Some((key, after_colon)) = key_at(line, column)? else {
                    return Err(syntax(line.number, "expected a key"));
                };
                let quoted = line.text[column..].starts_with(['"', '\'']);
                if !quoted && self.document.non_string_key.is_none() && !scalar::is_string_key(&key)
                {
                    self.document.non_string_key = Some(line.number);
                }
                if key == "<<" {
                    return Err(unsupported("merge key `<<`", line.number));
                }
                let mut path = parent_path;
                path.push(key);
                if self.stack.len() == 1 {
                    self.top_level_key(line, &path)?;
                }
                let content = skip_blanks(line.text, after_colon);
                let rest = &line.text[content..];
                if rest.is_empty() || rest.starts_with('#') {
                    if rest.starts_with('#') {
                        self.trailing_comment(line, content, &path);
                    }
                    self.note_path(&path);
                    self.pending = Some(Pending {
                        indent: column,
                        path,
                        from_key: true,
                    });
                    return Ok(());
                }
                self.value(line, content, column, path)
            }
        }
    }

    /// The value of a key or list item, starting at `column`.
    fn value(
        &mut self,
        line: Line<'a>,
        column: usize,
        owner_indent: usize,
        path: Vec<String>,
    ) -> Result<(), Error> {
        let text = line.text;
        let line_number = line.number;
        let rest = &text[column..];
        match rest.as_bytes().first().copied().unwrap_or_default() {
            b'"' => {
                let end = scalar::double_quoted_end(text, column).ok_or_else(|| {
                    unsupported("multi-line or unterminated quoted string", line_number)
                })?;
                self.quoted(
                    line,
                    column..end,
                    ScalarStyle::DoubleQuoted,
                    owner_indent,
                    &path,
                )
            }
            b'\'' => {
                let end = scalar::single_quoted_end(text, column).ok_or_else(|| {
                    unsupported("multi-line or unterminated quoted string", line_number)
                })?;
                self.quoted(
                    line,
                    column..end,
                    ScalarStyle::SingleQuoted,
                    owner_indent,
                    &path,
                )
            }
            b'|' | b'>' => self.block(line, column, owner_indent, &path),
            open @ (b'{' | b'[') => {
                let close = if open == b'{' { '}' } else { ']' };
                let inner = &rest[1..];
                match inner.find(close) {
                    Some(position) if inner[..position].trim_matches(BLANKS).is_empty() => {
                        if let Some(comment) =
                            scalar::rest_of_line(text, column + position + 2, line_number)?
                        {
                            self.trailing_comment(line, comment, &path);
                        }
                        self.note_path(&path);
                        Ok(())
                    }
                    _ => Err(unsupported("non-empty flow collection", line_number)),
                }
            }
            b'&' => Err(unsupported("anchor", line_number)),
            b'*' => Err(unsupported("alias", line_number)),
            b'!' => Err(unsupported("tag", line_number)),
            b'?' if rest == "?" || rest.starts_with("? ") => {
                Err(unsupported("complex key", line_number))
            }
            b'@' | b'`' | b'%' => Err(syntax(
                line_number,
                "reserved character at the start of a value",
            )),
            b'-' if is_dash(rest) => Err(syntax(line_number, "list item on the line of a key")),
            _ => {
                let token = scalar::plain_token(text, column);
                let plain = &text[column..token.end];
                let mut value = scalar::decode(plain, line_number)?;
                let mut sops_number = false;
                if matches!(value, Some(ClearValue::Str(_)))
                    && let Some(read) = number::read(plain)
                {
                    value = Some(read);
                    sops_number = true;
                }
                if let Some(comment) = token.comment {
                    self.trailing_comment(line, comment, &path);
                }
                self.push_scalar(
                    line,
                    line.start + column..line.start + token.end,
                    ScalarStyle::Plain,
                    owner_indent,
                    path,
                    value,
                );
                if let Some(scalar) = self.document.scalars.last_mut() {
                    scalar.sops_number = sops_number;
                }
                Ok(())
            }
        }
    }

    fn quoted(
        &mut self,
        line: Line<'a>,
        token: Range<usize>,
        style: ScalarStyle,
        owner_indent: usize,
        path: &[String],
    ) -> Result<(), Error> {
        let comment = scalar::rest_of_line(line.text, token.end, line.number)?;
        let value = scalar::decode(&line.text[token.clone()], line.number)?;
        let span = line.start + token.start..line.start + token.end;
        self.push_scalar(line, span, style, owner_indent, path.to_vec(), value);
        if let Some(comment) = comment {
            self.trailing_comment(line, comment, path);
        }
        Ok(())
    }

    /// A literal or folded block scalar: header on this line, content on the following, more indented
    /// lines.
    fn block(
        &mut self,
        line: Line<'a>,
        column: usize,
        owner_indent: usize,
        path: &[String],
    ) -> Result<(), Error> {
        let bytes = line.text.as_bytes();
        let mut header_end = column + 1;
        let mut keep = false;
        // Optional chomping indicator (`+`, `-`) and indentation indicator (`1`-`9`), in any order.
        for _ in 0..2 {
            match bytes.get(header_end) {
                Some(b'+') => keep = true,
                Some(b'-' | b'1'..=b'9') => {}
                _ => break,
            }
            header_end += 1;
        }
        let comment = scalar::rest_of_line(line.text, header_end, line.number)?;

        // Content: blank lines and lines indented more than the owner of the value.
        let mut next = self.index + 1;
        let mut last_content = None;
        while let Some(candidate) = self.lines.get(next) {
            let trimmed = candidate.text.trim_start_matches(' ');
            if !trimmed.is_empty() {
                if candidate.text.len() - trimmed.len() <= owner_indent {
                    break;
                }
                last_content = Some(next);
            }
            next += 1;
        }
        let consumed = &self.lines[self.index + 1..next];
        // The content is re-read under a key at column 0: remove the owner's indentation, so that an
        // explicit indentation indicator keeps its meaning (relative to the owner).
        let mut content = String::new();
        for consumed_line in consumed {
            let text = consumed_line.text;
            let removable = text.len() - text.trim_start_matches(' ').len();
            content.push_str(&text[removable.min(owner_indent)..]);
            content.push('\n');
        }
        // Without an end of line at the end of the document, the value has none either.
        if next == self.lines.len() && !self.source_ends_with_newline {
            content.pop();
        }
        let value = scalar::decode_block(&line.text[column..header_end], &content, line.number)?;

        // With `+` (keep), trailing blank lines are part of the value, hence of the span.
        let last_line = if keep {
            next - 1
        } else {
            last_content.unwrap_or(self.index)
        };
        let span_end = if last_line == self.index {
            line.start + header_end
        } else {
            let last = self.lines[last_line];
            last.start + last.text.len()
        };
        self.push_scalar(
            line,
            line.start + column..span_end,
            ScalarStyle::Block,
            owner_indent,
            path.to_vec(),
            Some(value),
        );
        if let Some(comment) = comment {
            self.trailing_comment(line, comment, path);
        }
        self.index = last_line.max(self.index);
        Ok(())
    }

    fn push(&mut self, indent: usize, kind: Kind, path: Vec<String>) {
        self.stack.push(Context { indent, kind, path });
    }

    fn push_scalar(
        &mut self,
        line: Line<'a>,
        span: Range<usize>,
        style: ScalarStyle,
        owner_indent: usize,
        path: Vec<String>,
        value: Option<ClearValue>,
    ) {
        self.note_path(&path);
        self.document.scalars.push(ScalarNode {
            path,
            span,
            style,
            owner_indent,
            value,
            sops_number: false,
            line: line.number,
        });
    }

    /// Records the top-level keys around `sops`, to locate the metadata section.
    fn top_level_key(&mut self, line: Line<'a>, path: &[String]) -> Result<(), Error> {
        let is_sops = path.first().is_some_and(|key| key == "sops");
        match (&mut self.sops, is_sops) {
            (None, true) => self.sops = Some((line.start, None)),
            (Some(_), true) => return Err(syntax(line.number, "duplicate `sops` key")),
            (Some((_, end @ None)), false) => *end = Some(line.start),
            _ => {}
        }
        Ok(())
    }

    fn full_line_comment(&mut self, line: Line<'a>, indent: usize) {
        let span = line.start + indent + 1..line.start + line.text.len();
        let mut comment = CommentNode {
            span,
            candidate_paths: Vec::new(),
            line: line.number,
        };
        add_prefixes(&mut comment.candidate_paths, &self.previous_path);
        self.waiting_comments.push(self.document.comments.len());
        self.document.comments.push(comment);
    }

    fn trailing_comment(&mut self, line: Line<'a>, hash: usize, path: &[String]) {
        let mut comment = CommentNode {
            span: line.start + hash + 1..line.start + line.text.len(),
            candidate_paths: Vec::new(),
            line: line.number,
        };
        add_prefixes(&mut comment.candidate_paths, path);
        self.document.comments.push(comment);
    }

    /// A value was seen at `path`: waiting full-line comments may belong to its collection.
    fn note_path(&mut self, path: &[String]) {
        for index in self.waiting_comments.drain(..) {
            if let Some(comment) = self.document.comments.get_mut(index) {
                add_prefixes(&mut comment.candidate_paths, path);
            }
        }
        path.clone_into(&mut self.previous_path);
    }
}

/// Finds a key at `column`: returns it with the column just after its `:`.
fn key_at(line: Line<'_>, column: usize) -> Result<Option<(String, usize)>, Error> {
    let text = line.text;
    let rest = &text[column..];
    let quoted_end = match rest.as_bytes().first() {
        Some(b'"') => scalar::double_quoted_end(text, column),
        Some(b'\'') => scalar::single_quoted_end(text, column),
        Some(b'?') if rest == "?" || rest.starts_with("? ") => {
            return Err(unsupported("complex key", line.number));
        }
        Some(b'[' | b'{' | b'&' | b'*' | b'!' | b'|' | b'>' | b'#' | b'@' | b'`' | b'%') | None => {
            return Ok(None);
        }
        Some(_) => {
            let limit = scalar::comment_start(text, column).unwrap_or(text.len());
            let bytes = text.as_bytes();
            let colon = (column..limit).find(|&index| {
                bytes[index] == b':' && matches!(bytes.get(index + 1), None | Some(b' ' | b'\t'))
            });
            return Ok(colon.and_then(|colon| {
                let key = text[column..colon].trim_end_matches(BLANKS);
                (!key.is_empty()).then(|| (key.to_owned(), colon + 1))
            }));
        }
    };
    let Some(end) = quoted_end else {
        return Ok(None);
    };
    let after = skip_blanks(text, end);
    let bytes = text.as_bytes();
    if bytes.get(after) == Some(&b':') && matches!(bytes.get(after + 1), None | Some(b' ' | b'\t'))
    {
        let key = scalar::decode_key(&text[column..end], line.number)?;
        Ok(Some((key, after + 1)))
    } else {
        Ok(None)
    }
}

/// Whether a line holds `{}` alone (blanks inside, and a trailing comment, allowed).
fn is_empty_map(rest: &str) -> bool {
    let value = &rest[..scalar::comment_start(rest, 0).unwrap_or(rest.len())];
    value
        .trim_end_matches(BLANKS)
        .strip_prefix('{')
        .and_then(|inner| inner.strip_suffix('}'))
        .is_some_and(|inner| inner.trim_matches(BLANKS).is_empty())
}

fn is_dash(rest: &str) -> bool {
    rest == "-" || rest.starts_with("- ") || rest.starts_with("-\t")
}

/// First column at or after `from` that is not a space or a tab.
fn skip_blanks(text: &str, from: usize) -> usize {
    from + text[from..].len() - text[from..].trim_start_matches(BLANKS).len()
}

/// Adds every prefix of `path` (root included) to `paths`, without duplicates.
fn add_prefixes(paths: &mut Vec<Vec<String>>, path: &[String]) {
    for length in 0..=path.len() {
        let prefix = &path[..length];
        if !paths.iter().any(|known| known == prefix) {
            paths.push(prefix.to_vec());
        }
    }
}

/// Characters that end a line in YAML 1.1, besides LF and CR.
pub(super) const UNICODE_BREAKS: [char; 3] = ['\u{85}', '\u{2028}', '\u{2029}'];

/// Refuses the line breaks that the YAML parser knows and the scanner does not: a carriage return alone,
/// U+0085, U+2028 and U+2029, except in a quoted string, which is read by the parser. A byte order mark
/// at the start of another line than the first shifts it in the same way.
fn refuse_other_line_breaks(source: &str, document: &Document) -> Result<(), Error> {
    for (position, character) in source.char_indices() {
        let after = &source[position + character.len_utf8()..];
        let refused = match character {
            '\r' => !after.starts_with('\n'),
            other if UNICODE_BREAKS.contains(&other) => true,
            '\u{feff}' => source[..position].ends_with('\n'),
            _ => false,
        };
        let quoted = || {
            document.scalars.iter().any(|scalar| {
                matches!(
                    scalar.style,
                    ScalarStyle::SingleQuoted | ScalarStyle::DoubleQuoted
                ) && scalar.span.contains(&position)
            })
        };
        if refused && !quoted() {
            let line = source[..position].matches('\n').count() + 1;
            return Err(unsupported("line break other than LF and CRLF", line));
        }
    }
    Ok(())
}

/// The source without its byte order mark. The YAML parser counts it as a column, which would make the
/// first key more indented than the others.
pub(super) fn without_bom(source: &str) -> &str {
    source.strip_prefix('\u{feff}').unwrap_or(source)
}

/// Splits the source into lines, keeping byte offsets; `\r\n` and a leading byte order mark are handled.
fn split_lines(source: &str) -> Vec<Line<'_>> {
    let mut lines = Vec::new();
    let mut start = 0;
    for (index, raw) in source.split_inclusive('\n').enumerate() {
        let mut text = raw.strip_suffix('\n').unwrap_or(raw);
        text = text.strip_suffix('\r').unwrap_or(text);
        let mut line_start = start;
        if index == 0 {
            line_start = text.len() - without_bom(text).len();
            text = without_bom(text);
        }
        lines.push(Line {
            number: index + 1,
            start: line_start,
            text,
        });
        start += raw.len();
    }
    lines
}

#[cfg(test)]
#[path = "scanner_tests.rs"]
mod tests;

//! `set` / `unset` on a YAML document of the block-style subset of sops-mini, in place: only the lines
//! of the changed entry are rewritten, so comments and layout elsewhere are kept.
//!
//! The text is cut into entries (`key: value`) and list items (`- value`) with their byte ranges; the
//! new entry or item is written by `yaml_serde` and indented in place. The result is then checked: it
//! must parse to the original document with exactly this change.

use std::ops::Range;

use yaml_serde::Value as Yaml;

use super::{Change, not_a_list, not_a_map, not_found};
use crate::key_path::{KeyPath, Step};

pub(super) fn apply(clear: &str, path: &KeyPath, change: &Change) -> Result<String, String> {
    // The byte order mark is not written back, like by `encrypt`: it would shift the first line.
    let clear = clear.strip_prefix('\u{feff}').unwrap_or(clear);
    let mut text = clear.to_owned();
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    let edited = Editor::new(&text).apply(&path.steps, change)?;
    check(clear, &edited, &path.steps, change)?;
    Ok(edited)
}

/// A node of the document, as far as editing needs it.
#[derive(Debug)]
enum Node {
    Map(Vec<Child>),
    Seq(Vec<Child>),
    /// A scalar (inline or block), or a non-empty flow collection.
    Scalar,
    /// Nothing (null), `{}` or `[]`.
    Empty,
}

/// An entry of a map or an item of a list.
#[derive(Debug)]
struct Child {
    /// `None` for a list item.
    key: Option<String>,
    /// From the key (or `-`) to the end of the last line of the value.
    range: Range<usize>,
    /// Column of the key or `-`.
    column: usize,
    /// True when the key or `-` follows a `- ` on the same line.
    mid_line: bool,
    /// Start of the line of the key or `-`.
    line_start: usize,
    value: Node,
}

struct Editor<'a> {
    text: &'a str,
    /// (start, end with the end of line) of every line.
    lines: Vec<(usize, usize)>,
}

impl<'a> Editor<'a> {
    fn new(text: &'a str) -> Self {
        let mut lines = Vec::new();
        let mut start = 0;
        for line in text.split_inclusive('\n') {
            lines.push((start, start + line.len()));
            start += line.len();
        }
        Self { text, lines }
    }

    fn line(&self, index: usize) -> &'a str {
        let (start, end) = self.lines[index];
        self.text[start..end].trim_end_matches(['\n', '\r'])
    }

    fn indent(&self, index: usize) -> usize {
        let line = self.line(index);
        line.len() - line.trim_start_matches(' ').len()
    }

    /// A line holding something else than spaces and a comment.
    fn significant(&self, index: usize) -> bool {
        let content = self.line(index).trim_start();
        !content.is_empty() && !content.starts_with('#')
    }

    fn next_significant(&self, mut index: usize) -> Option<usize> {
        while index < self.lines.len() {
            if self.significant(index) {
                return Some(index);
            }
            index += 1;
        }
        None
    }

    /// The root map, or `None` for an empty document (`{}`, or nothing).
    fn root(&self) -> Result<Option<Vec<Child>>, String> {
        let Some(mut first) = self.next_significant(0) else {
            return Ok(None);
        };
        if self.line(first).trim_end() == "---" {
            match self.next_significant(first + 1) {
                Some(next) => first = next,
                None => return Ok(None),
            }
        }
        if strip_comment(self.line(first).trim()) == "{}" {
            return Ok(None);
        }
        match self.collection(first, 0)? {
            (Node::Map(children), _) => Ok(Some(children)),
            _ => Err("the root of the document is not a map".to_owned()),
        }
    }

    /// The map or list whose first key or `-` is at `column` of line `line`; returns the node and the
    /// index of the line after it.
    fn collection(&self, line: usize, column: usize) -> Result<(Node, usize), String> {
        let is_seq = is_dash(&self.line(line)[column..]);
        let mut children = Vec::new();
        let mut current = Some(line);
        let mut mid_line = column > 0 && self.indent(line) < column;
        while let Some(index) = current {
            let (child, next) = if is_seq {
                self.item(index, column, mid_line)?
            } else {
                self.entry(index, column, mid_line)?
            };
            children.push(child);
            mid_line = false;
            current = self.next_significant(next).filter(|&following| {
                self.indent(following) == column
                    && is_dash(self.line(following).trim_start()) == is_seq
            });
            if current.is_none() {
                let node = if is_seq {
                    Node::Seq(children)
                } else {
                    Node::Map(children)
                };
                return Ok((node, next));
            }
        }
        Err("empty collection".to_owned())
    }

    fn entry(&self, line: usize, column: usize, mid_line: bool) -> Result<(Child, usize), String> {
        let content = &self.line(line)[column..];
        let (key, rest) = split_key(content)
            .ok_or_else(|| format!("line {}: expected `key: value`", line + 1))?;
        let (value, next) = self.value(line, column, rest, true)?;
        Ok((
            self.child(Some(key), line, column, mid_line, next, value),
            next,
        ))
    }

    fn item(&self, line: usize, column: usize, mid_line: bool) -> Result<(Child, usize), String> {
        let content = &self.line(line)[column..];
        let rest = content.strip_prefix('-').unwrap_or_default();
        let inner = rest.trim_start_matches(' ');
        let inner_column = column + 1 + (rest.len() - inner.len());
        let (value, next) = if is_dash(inner) || split_key(inner).is_some() {
            self.collection(line, inner_column)?
        } else {
            self.value(line, column, rest, false)?
        };
        Ok((self.child(None, line, column, mid_line, next, value), next))
    }

    /// The value after `key:` or `-` (`rest`), and the index of the line after it.
    fn value(
        &self,
        line: usize,
        column: usize,
        rest: &str,
        after_key: bool,
    ) -> Result<(Node, usize), String> {
        let inline = strip_comment(rest.trim());
        if inline.starts_with('|') || inline.starts_with('>') {
            // Block scalar: every following line indented more than the key, blank lines included.
            let mut next = line + 1;
            while next < self.lines.len()
                && (self.line(next).trim().is_empty() || self.indent(next) > column)
            {
                next += 1;
            }
            // Trailing blank lines are not part of the entry.
            while next > line + 1 && self.line(next - 1).trim().is_empty() {
                next -= 1;
            }
            return Ok((Node::Scalar, next));
        }
        if matches!(inline, "{}" | "[]") {
            return Ok((Node::Empty, line + 1));
        }
        if !inline.is_empty() {
            return Ok((Node::Scalar, line + 1));
        }
        match self.next_significant(line + 1) {
            Some(following)
                if self.indent(following) > column
                    || (after_key
                        && self.indent(following) == column
                        && is_dash(self.line(following).trim_start())) =>
            {
                self.collection(following, self.indent(following))
            }
            _ => Ok((Node::Empty, line + 1)),
        }
    }

    fn child(
        &self,
        key: Option<String>,
        line: usize,
        column: usize,
        mid_line: bool,
        next: usize,
        value: Node,
    ) -> Child {
        let line_start = self.lines[line].0;
        let end = self.lines[next - 1].1;
        Child {
            key,
            range: line_start + column..end,
            column,
            mid_line,
            line_start,
            value,
        }
    }

    fn apply(&self, steps: &[Step], change: &Change) -> Result<String, String> {
        let Some(root) = self.root()? else {
            // Empty document: only a new key can be set.
            return match change {
                Change::Unset => Err(not_found(steps, 1)),
                Change::Set(value) => {
                    let Some(Step::Key(key)) = steps.first() else {
                        return Err(not_a_list(steps, 0));
                    };
                    let value = super::nested(steps, 1, value)?;
                    render_entry(key, &value, 0)
                }
            };
        };
        let mut children = &root;
        let mut is_map = true;
        let mut owner: Option<&Child> = None;
        for (done, step) in steps.iter().enumerate() {
            let last = done + 1 == steps.len();
            let found = match (step, is_map) {
                (Step::Key(key), true) => children
                    .iter()
                    .position(|child| child.key.as_deref() == Some(key)),
                (Step::Index(index), false) => (*index < children.len()).then_some(*index),
                (Step::Key(_), false) => return Err(not_a_map(steps, done)),
                (Step::Index(_), true) => return Err(not_a_list(steps, done)),
            };
            let Some(position) = found else {
                return match (change, step) {
                    (Change::Set(value), Step::Key(key)) => {
                        let value = super::nested(steps, done + 1, value)?;
                        self.insert_entry(children, key, &value)
                    }
                    _ => Err(not_found(steps, done + 1)),
                };
            };
            let child = &children[position];
            if last {
                return match change {
                    Change::Set(value) => self.replace(child, value),
                    Change::Unset => self.remove(children, position, owner, is_map),
                };
            }
            match &child.value {
                Node::Map(inner) => {
                    children = inner;
                    is_map = true;
                }
                Node::Seq(inner) => {
                    children = inner;
                    is_map = false;
                }
                Node::Empty => {
                    return match (change, &steps[done + 1]) {
                        (Change::Set(value), Step::Key(_)) => {
                            let value = super::nested(steps, done + 1, value)?;
                            self.replace(child, &value)
                        }
                        _ => Err(not_found(steps, done + 2)),
                    };
                }
                Node::Scalar => {
                    return Err(match &steps[done + 1] {
                        Step::Key(_) => not_a_map(steps, done + 1),
                        Step::Index(_) => not_a_list(steps, done + 1),
                    });
                }
            }
            owner = Some(child);
        }
        Err(not_found(steps, steps.len()))
    }

    /// Writes a child again with a new value. A one-line child written on one line keeps the comment
    /// at the end of its line.
    fn replace(&self, child: &Child, value: &serde_json::Value) -> Result<String, String> {
        let mut rendered = match &child.key {
            Some(key) => render_entry(key, value, child.column)?,
            None => render_item(value, child.column)?,
        };
        let original = &self.text[child.range.clone()];
        if original.lines().count() == 1 && rendered.lines().count() == 1 {
            let line = original.trim_end_matches(['\n', '\r']);
            let comment = &line[strip_comment(line).len()..];
            if !comment.trim().is_empty() {
                rendered = format!("{}{comment}\n", rendered.trim_end_matches('\n'));
            }
        }
        Ok(self.splice(child.range.clone(), &rendered))
    }

    /// Adds an entry at the end of a map.
    fn insert_entry(
        &self,
        children: &[Child],
        key: &str,
        value: &serde_json::Value,
    ) -> Result<String, String> {
        let last = children.last().ok_or("empty map")?;
        let rendered = render_entry(key, value, last.column)?;
        let at = last.range.end;
        Ok(self.splice(at..at, &format!("{}{rendered}", " ".repeat(last.column))))
    }

    /// Removes a child; a collection left empty becomes `{}` or `[]`.
    fn remove(
        &self,
        children: &[Child],
        position: usize,
        owner: Option<&Child>,
        is_map: bool,
    ) -> Result<String, String> {
        let child = &children[position];
        if children.len() == 1 {
            let empty = if is_map {
                serde_json::json!({})
            } else {
                serde_json::json!([])
            };
            return match owner {
                Some(owner) => self.replace(owner, &empty),
                None => Ok("{}\n".to_owned()),
            };
        }
        if child.mid_line {
            // The first child after `- `: the next one moves up to its place.
            let next = &children[position + 1];
            return Ok(self.splice(child.range.start..next.range.start, ""));
        }
        Ok(self.splice(child.line_start..child.range.end, ""))
    }

    fn splice(&self, range: Range<usize>, replacement: &str) -> String {
        format!(
            "{}{replacement}{}",
            &self.text[..range.start],
            &self.text[range.end..]
        )
    }
}

/// A line content starting with a list item.
fn is_dash(content: &str) -> bool {
    content == "-" || content.starts_with("- ") || content.starts_with("-\t")
}

/// `key: rest` (plain, single- or double-quoted key); `None` when the content is not an entry.
fn split_key(content: &str) -> Option<(String, &str)> {
    let (token, rest) = if content.starts_with(['"', '\'']) {
        let quote = content.chars().next()?;
        let mut escaped = false;
        let end = content
            .char_indices()
            .skip(1)
            .find(|&(_, character)| {
                let found = character == quote && !escaped;
                escaped = quote == '"' && character == '\\' && !escaped;
                found
            })?
            .0;
        (&content[..=end], content[end + 1..].strip_prefix(':')?)
    } else {
        let end = content
            .match_indices(':')
            .map(|(position, _)| position)
            .find(|&position| {
                content[position + 1..].is_empty()
                    || content[position + 1..].starts_with([' ', '\t'])
            })?;
        let token = &content[..end];
        if token.is_empty() || token.contains(" #") || token.starts_with(['#', '-', '[', '{']) {
            return None;
        }
        (token, &content[end + 1..])
    };
    if !(rest.is_empty() || rest.starts_with([' ', '\t'])) {
        return None;
    }
    let key = yaml_serde::from_str::<String>(token).ok()?;
    Some((key, rest))
}

/// A value without its trailing comment (` #…`), outside quotes.
fn strip_comment(value: &str) -> &str {
    let mut quote = None;
    let mut previous = ' ';
    for (position, character) in value.char_indices() {
        match (quote, character) {
            (None, '"' | '\'') if previous == ' ' || position == 0 => quote = Some(character),
            (Some(open), _) if character == open => quote = None,
            (None, '#') if previous == ' ' || previous == '\t' => {
                return value[..position].trim_end();
            }
            _ => {}
        }
        previous = character;
    }
    value
}

/// `key: value` written by `yaml_serde`, every line after the first indented by `column`.
fn render_entry(key: &str, value: &serde_json::Value, column: usize) -> Result<String, String> {
    let mut map = serde_json::Map::new();
    map.insert(key.to_owned(), value.clone());
    render(&serde_json::Value::Object(map), column)
}

/// `- value` written by `yaml_serde`, every line after the first indented by `column`.
fn render_item(value: &serde_json::Value, column: usize) -> Result<String, String> {
    render(&serde_json::Value::Array(vec![value.clone()]), column)
}

fn render(value: &serde_json::Value, column: usize) -> Result<String, String> {
    let mut value = value.clone();
    let mut quoted = Quoted::new(&value);
    quoted.take_all(&mut value);
    let text =
        yaml_serde::to_string(&value).map_err(|error| format!("cannot write YAML: {error}"))?;
    let text = quoted.put_back(text);
    let padding = " ".repeat(column);
    let mut result = String::new();
    for (position, line) in text.split_inclusive('\n').enumerate() {
        if position > 0 && line != "\n" {
            result.push_str(&padding);
        }
        result.push_str(line);
    }
    Ok(result)
}

/// Strings that sops would read as numbers or dates without quotes (`0644`, `1_000`, `2020-01-01`):
/// `yaml_serde` does not quote them all. They are replaced by markers, then by their quoted text once the YAML is written.
struct Quoted {
    /// A word that the value does not contain.
    marker: String,
    texts: Vec<String>,
}

impl Quoted {
    fn new(value: &serde_json::Value) -> Self {
        let text = value.to_string();
        let mut marker = "quoted".to_owned();
        while text.contains(&marker) {
            marker.push('q');
        }
        Self {
            marker,
            texts: Vec::new(),
        }
    }

    /// The marker number `index`, closed by a letter so that none is the start of another.
    fn marker(&self, index: usize) -> String {
        format!("{}{index}z", self.marker)
    }

    fn take(&mut self, text: &mut String) {
        // Wider than the numbers and dates of sops: quotes never change a string.
        let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
        let number = (digits.starts_with('0') || digits.contains('_'))
            && digits.starts_with(|first: char| first.is_ascii_digit() || first == '_')
            && digits
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"_.+-".contains(&byte));
        let date = text.len() > 4
            && text.bytes().take(4).all(|byte| byte.is_ascii_digit())
            && text[4..].starts_with('-')
            && text
                .bytes()
                .all(|byte| byte.is_ascii_digit() || b"-+:.,Tt Z".contains(&byte));
        if number || date {
            let marker = self.marker(self.texts.len());
            self.texts.push(std::mem::replace(text, marker));
        }
    }

    fn take_all(&mut self, value: &mut serde_json::Value) {
        match value {
            serde_json::Value::String(text) => self.take(text),
            serde_json::Value::Array(items) => {
                for item in items {
                    self.take_all(item);
                }
            }
            serde_json::Value::Object(entries) => {
                *entries = std::mem::take(entries)
                    .into_iter()
                    .map(|(mut key, mut item)| {
                        self.take(&mut key);
                        self.take_all(&mut item);
                        (key, item)
                    })
                    .collect();
            }
            _ => {}
        }
    }

    fn put_back(&self, mut yaml: String) -> String {
        for (index, text) in self.texts.iter().enumerate() {
            yaml = yaml.replacen(&self.marker(index), &format!("\"{text}\""), 1);
        }
        yaml
    }
}

/// The edited text must parse to the original document with exactly this change.
fn check(original: &str, edited: &str, steps: &[Step], change: &Change) -> Result<(), String> {
    // An empty document (nothing, or only `---`) is an empty map.
    let parse = |text: &str| match yaml_serde::from_str::<Yaml>(text) {
        Ok(Yaml::Null) => Ok(Yaml::Mapping(yaml_serde::Mapping::new())),
        parsed => parsed.map_err(|error| error.to_string()),
    };
    let mut expected = parse(original)?;
    let change = match change {
        Change::Set(value) => Change::Set(value.clone()),
        Change::Unset => Change::Unset,
    };
    edit_tree(&mut expected, steps, 0, &change)?;
    let found = parse(edited)
        .map_err(|error| format!("the edited document is not valid YAML ({error})"))?;
    if found == expected {
        Ok(())
    } else {
        Err("this change cannot be written in place in this document (use `edit`)".to_owned())
    }
}

/// The same change on a parsed document.
fn edit_tree(node: &mut Yaml, steps: &[Step], done: usize, change: &Change) -> Result<(), String> {
    let Some(step) = steps.get(done) else {
        return Ok(());
    };
    let last = done + 1 == steps.len();
    match (node, step) {
        (Yaml::Mapping(map), Step::Key(key)) => {
            let yaml_key = Yaml::String(key.clone());
            if last {
                return match change {
                    Change::Set(value) => {
                        map.insert(yaml_key, to_yaml(value)?);
                        Ok(())
                    }
                    Change::Unset => map
                        .shift_remove(&yaml_key)
                        .map(|_| ())
                        .ok_or_else(|| not_found(steps, done + 1)),
                };
            }
            match (map.get_mut(&yaml_key), change) {
                (Some(child), _) if !is_empty(child) => edit_tree(child, steps, done + 1, change),
                (_, Change::Unset) => Err(not_found(steps, done + 1)),
                (_, Change::Set(value)) => {
                    let value = super::nested(steps, done + 1, value)?;
                    map.insert(yaml_key, to_yaml(&value)?);
                    Ok(())
                }
            }
        }
        (Yaml::Sequence(items), Step::Index(index)) => {
            if *index >= items.len() {
                return Err(not_found(steps, done + 1));
            }
            if !last {
                return edit_tree(&mut items[*index], steps, done + 1, change);
            }
            match change {
                Change::Set(value) => items[*index] = to_yaml(value)?,
                Change::Unset => {
                    items.remove(*index);
                }
            }
            Ok(())
        }
        (_, Step::Key(_)) => Err(not_a_map(steps, done)),
        (_, Step::Index(_)) => Err(not_a_list(steps, done)),
    }
}

fn is_empty(value: &Yaml) -> bool {
    match value {
        Yaml::Null => true,
        Yaml::Mapping(map) => map.is_empty(),
        Yaml::Sequence(items) => items.is_empty(),
        _ => false,
    }
}

fn to_yaml(value: &serde_json::Value) -> Result<Yaml, String> {
    yaml_serde::to_value(value).map_err(|error| error.to_string())
}

#[cfg(test)]
#[path = "yaml_tests.rs"]
mod tests;

//! Result of the YAML scan: where every value and comment is in the source text.
//!
//! The text itself is never rebuilt from a tree: encryption and decryption replace these spans in place,
//! so everything else (comments, blank lines, indentation, key order) stays untouched.

use std::ops::Range;

use crate::format::value_type::ClearValue;

/// Scanned YAML document.
#[derive(Debug, Default)]
pub(crate) struct Document {
    /// Scalar values, in document order (implicit nulls and empty `{}` / `[]` are not listed).
    pub(crate) scalars: Vec<ScalarNode>,
    /// Comments, in document order.
    pub(crate) comments: Vec<CommentNode>,
    /// Byte range of the top-level `sops:` entry (from its line start to the end of its block).
    pub(crate) sops: Option<Range<usize>>,
    /// Byte range of the line of a root written `{}` (an empty document), end of line included: sops
    /// writes such a document as the `sops` section alone, so encryption removes this line.
    pub(crate) empty_root: Option<Range<usize>>,
    /// 1-based line of the first key that is not a string (`8080:`, `true:`).
    pub(crate) non_string_key: Option<usize>,
}

/// How a scalar is written in the source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ScalarStyle {
    Plain,
    SingleQuoted,
    DoubleQuoted,
    /// Literal (`|`) or folded (`>`) block scalar.
    Block,
}

/// A scalar value and its location.
#[derive(Debug)]
pub(crate) struct ScalarNode {
    /// Keys from the root; list items do not add a segment (like sops).
    pub(crate) path: Vec<String>,
    /// Byte range of the scalar in the source (quotes and block content included).
    pub(crate) span: Range<usize>,
    pub(crate) style: ScalarStyle,
    /// Column of the key or `-` that owns the value (block scalars are indented relative to it).
    pub(crate) owner_indent: usize,
    /// Decoded value; `None` for an explicit null (`null`, `~`).
    pub(crate) value: Option<ClearValue>,
    /// The value is a number or a date for sops only (`0644`, `2020-01-01`, see `resolve.rs`);
    /// sops-mini read it as a string before 0.2.7.
    pub(crate) sops_only: bool,
    /// 1-based line, for error messages.
    pub(crate) line: usize,
}

/// A comment and its location.
#[derive(Debug)]
pub(crate) struct CommentNode {
    /// Byte range of the comment text, after `#` and up to the end of the line.
    pub(crate) span: Range<usize>,
    /// Paths that sops may have used as additional data when it encrypted this comment: the prefixes of
    /// the paths of the values around it. AES-GCM authentication tells which one is right.
    pub(crate) candidate_paths: Vec<Vec<String>>,
    /// 1-based line, for error messages.
    pub(crate) line: usize,
}

//! Comments encrypted by sops. sops-mini never encrypts comments, but sops does by default:
//! `#ENC[…,type:comment]` lines, and `- ENC[…,type:comment]` items inside lists. Both become clear `#`
//! comments again. They are not part of the MAC.

use std::ops::Range;

use zeroize::Zeroizing;

use crate::Error;
use crate::crypto::aead;
use crate::crypto::data_key::DataKey;
use crate::format::enc_value::{self, EncValue};
use crate::format::value_type::ValueType;
use crate::tree::value::{additional_data, corrupted, parse_enc};
use crate::yaml::backend::inside;
use crate::yaml::document::{Document, ScalarNode};
use crate::yaml::rewrite::Replacement;

/// Decrypts every `#ENC[…]` comment line outside the `sops` section; clear comments stay as they are.
pub(super) fn decrypt_comments(
    source: &str,
    document: &Document,
    sops_section: &Range<usize>,
    data_key: &DataKey,
) -> Result<Vec<Replacement>, Error> {
    let mut replacements = Vec::new();
    for comment in &document.comments {
        let body = &source[comment.span.clone()];
        if inside(&comment.span, Some(sops_section)) || !enc_value::is_encrypted(body) {
            continue;
        }
        let enc = parse_enc(body, &[])?;
        let text = decrypt_comment(&enc, &comment.candidate_paths, data_key, comment.line)?;
        replacements.push(Replacement::new(comment.span.clone(), text.as_str()));
    }
    Ok(replacements)
}

/// A comment written by sops as a list item (`- ENC[…,type:comment]`) becomes a `#` line again.
pub(super) fn open_comment_item(
    source: &str,
    scalar: &ScalarNode,
    enc: &EncValue,
    data_key: &DataKey,
) -> Result<Replacement, Error> {
    let before = source[..scalar.span.start].trim_end_matches([' ', '\t']);
    let dash = before
        .strip_suffix('-')
        .map(str::len)
        .ok_or_else(|| corrupted(&scalar.path, "encrypted comment outside a list item"))?;
    // The comment belongs to the list or to one of its parents.
    let candidates: Vec<Vec<String>> = (0..=scalar.path.len())
        .rev()
        .map(|length| scalar.path[..length].to_vec())
        .collect();
    let text = decrypt_comment(enc, &candidates, data_key, scalar.line)?;
    Ok(Replacement::new(
        dash..scalar.span.end,
        format!("#{}", text.as_str()),
    ))
}

/// Decrypts a comment. sops encrypted it with the path of a surrounding collection as additional
/// data; the candidates are tried and AES-GCM authentication tells the right one.
fn decrypt_comment(
    enc: &EncValue,
    candidates: &[Vec<String>],
    data_key: &DataKey,
    line: usize,
) -> Result<Zeroizing<String>, Error> {
    let corrupted_comment = |reason: &str| Error::Corrupted {
        path: format!("comment at line {line}"),
        reason: reason.to_owned(),
    };
    if enc.value_type != ValueType::Comment {
        return Err(corrupted_comment(
            "encrypted comment without the comment type",
        ));
    }
    let additional_data = candidates
        .iter()
        .map(|path| additional_data(path).into_bytes())
        .chain([Vec::new()]);
    for additional_data in additional_data {
        if let Ok(plaintext) = aead::decrypt(data_key, enc, &additional_data) {
            let text = String::from_utf8(plaintext.to_vec())
                .map_err(|_| corrupted_comment("decrypted comment is not UTF-8"))?;
            return Ok(Zeroizing::new(text));
        }
    }
    Err(corrupted_comment("authentication failed"))
}

#[cfg(test)]
#[path = "comments_tests.rs"]
mod tests;

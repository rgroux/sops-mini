//! Upper-case hexadecimal, as used by sops for the MAC (Go `fmt.Sprintf("%X", …)`).

/// Encodes bytes as upper-case hexadecimal.
pub(crate) fn encode_upper(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789ABCDEF";
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        text.push(char::from(DIGITS[usize::from(byte >> 4)]));
        text.push(char::from(DIGITS[usize::from(byte & 0x0f)]));
    }
    text
}

#[cfg(test)]
#[path = "hex_tests.rs"]
mod tests;

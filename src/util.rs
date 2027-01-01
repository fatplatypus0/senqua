//! Small shared helpers.
/// Last 200 characters of a tool's stderr, for error messages.
pub(crate) fn stderr_tail(bytes: &[u8]) -> String {
    let s = String::from_utf8_lossy(bytes);
    let s = s.trim();
    let chars: Vec<char> = s.chars().collect();
    let start = chars.len().saturating_sub(200);
    chars[start..].iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tail_keeps_the_end_and_survives_multibyte() {
        assert_eq!(stderr_tail(b"abcdef"), "abcdef");
        let long = "ü".repeat(300);
        let t = stderr_tail(long.as_bytes());
        assert_eq!(t.chars().count(), 200);
    }
}

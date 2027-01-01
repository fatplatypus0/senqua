//! Small shared helpers.
/// Last 200 characters of a tool's stderr, for error messages.
pub(crate) fn stderr_tail(bytes: &[u8]) -> String {
    let s = String::from_utf8_lossy(bytes);
    let s = s.trim();
    let chars: Vec<char> = s.chars().collect();
    let start = chars.len().saturating_sub(200);
    chars[start..].iter().collect()
}

/// Percent-encodes one query value, RFC 3986 unreserved characters only, so
/// `&`, `=`, spaces and non-ASCII in song titles can never break a URL.
pub fn query_value(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 3);
    for b in s.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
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

    #[test]
    fn query_value_encodes_unreserved_only() {
        assert_eq!(query_value("Simon & Garfunkel"), "Simon%20%26%20Garfunkel");
        assert_eq!(query_value("Björk"), "Bj%C3%B6rk");
        assert_eq!(query_value("A-B_C.D~E"), "A-B_C.D~E");
        assert_eq!(query_value("100%"), "100%25");
    }
}

/// The bytes behind a Base64 text, with or without padding; `None` when it has other characters.
pub fn decode(text: &str) -> Option<Vec<u8>> {
    let digit = |byte: u8| match byte {
        b'A'..=b'Z' => Some(byte - b'A'),
        b'a'..=b'z' => Some(byte - b'a' + 26),
        b'0'..=b'9' => Some(byte - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    };
    let digits: Vec<u8> = text
        .trim()
        .trim_end_matches('=')
        .bytes()
        .map(digit)
        .collect::<Option<_>>()?;
    let bytes = digits.chunks(4).flat_map(|chunk| {
        let bits = (0..4).fold(0u32, |bits, at| {
            (bits << 6) | u32::from(chunk.get(at).copied().unwrap_or(0))
        });
        let [_, bytes @ ..] = bits.to_be_bytes();
        bytes.into_iter().take(chunk.len().saturating_sub(1))
    });
    Some(bytes.collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_decode_base64_with_and_without_padding() {
        // given
        for (text, expected) in [("TWFu", "Man"), ("TWE=", "Ma"), ("TQ", "M")] {
            // when
            let bytes = decode(text).unwrap();
            // then
            assert_eq!(bytes, expected.as_bytes());
        }
        assert_eq!(decode("a b"), None);
    }
}

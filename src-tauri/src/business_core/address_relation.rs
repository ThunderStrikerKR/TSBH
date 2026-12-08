//! Shared textual address relationship; not address directory validation.
pub(super) fn normalize(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub(super) fn extends(short: &str, long: &str) -> bool {
    let short = normalize(short);
    let long = normalize(long);
    !short.is_empty() && long.strip_prefix(short.as_str()).is_some_and(|tail|
        tail.is_empty() || tail.starts_with(' ') || tail.starts_with('('))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn address_extension_respects_word_boundaries_and_spacing() {
        assert!(extends("서울시 가상로  20", "서울시 가상로 20 301호"));
        assert!(extends("서울시 가상로 20", "서울시 가상로 20(가상동)"));
        assert!(!extends("서울시 가상로 20", "서울시 가상로 201"));
        assert!(!extends("서울시 가상로 20", "서울시 다른로 20"));
    }
}

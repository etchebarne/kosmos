/// A token count as people say it: 940, 12k, 1.2M.
pub fn format_tokens(tokens: f64) -> String {
    if tokens < 1_000.0 {
        return format!("{tokens}");
    }
    if tokens < 1_000_000.0 {
        return format!("{}k", (tokens / 1_000.0).round());
    }
    // Rounded by hand: formatting alone sends an exact half down, where the count read 1.3M before.
    format!("{:.1}M", (tokens / 100_000.0).round() / 10.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_are_said_in_thousands_and_millions() {
        assert_eq!(format_tokens(0.0), "0");
        assert_eq!(format_tokens(940.0), "940");
        assert_eq!(format_tokens(1_000.0), "1k");
        assert_eq!(format_tokens(12_400.0), "12k");
        assert_eq!(format_tokens(999_499.0), "999k");
        assert_eq!(format_tokens(1_250_000.0), "1.3M");
    }
}

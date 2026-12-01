pub mod format;
pub mod handlers;
pub mod middleware;
pub mod views;

/// Name of the cookie that holds the number of items in the cart.
pub const CART_COOKIE: &str = "cart_count";

/// The cart badge text for a `cart_count` cookie value.
///
/// The cookie is valid only if it is 1 to 9 ASCII digits; anything else counts as an empty cart.
/// The badge caps at `99+`.
pub fn cart_badge(cookie: Option<&str>) -> String {
    let count = cookie
        .filter(|value| (1..=9).contains(&value.len()) && value.bytes().all(|byte| byte.is_ascii_digit()))
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(0);
    if count > 99 { "99+".to_owned() } else { count.to_string() }
}

#[cfg(test)]
mod tests {
    use super::cart_badge;

    #[test]
    fn rejects_garbage() {
        for value in ["", "-1", "+1", "1.5", "abc", " 3", "1234567890"] {
            assert_eq!(cart_badge(Some(value)), "0", "{value:?}");
        }
    }

    #[test]
    fn badge_caps_large_counts() {
        assert_eq!(cart_badge(Some("007")), "7");
        assert_eq!(cart_badge(Some("100")), "99+");
        assert_eq!(cart_badge(None), "0");
    }
}

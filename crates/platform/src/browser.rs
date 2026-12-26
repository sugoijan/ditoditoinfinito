//! The browser engine the web build runs in, by its user agent: what the
//! engines do differently is asked of this one name.

/// A browser engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Browser {
    /// Chrome, Edge and the rest.
    Chromium,
    /// Firefox.
    Gecko,
    /// Safari, and every browser on iOS.
    WebKit,
}

impl Browser {
    /// The engine a user agent string names.
    pub fn from_user_agent(ua: &str) -> Browser {
        if ua.contains("Firefox/") && !ua.contains("FxiOS") {
            Browser::Gecko
        } else if (ua.contains("Chrome/") || ua.contains("Chromium/")) && !ua.contains("CriOS") {
            Browser::Chromium
        } else if ua.contains("AppleWebKit") {
            Browser::WebKit
        } else {
            Browser::Chromium
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_user_agent_names_its_engine() {
        assert_eq!(
            Browser::from_user_agent(
                "Mozilla/5.0 (Macintosh; Intel Mac OS X 10.15; rv:131.0) Gecko/20100101 Firefox/131.0"
            ),
            Browser::Gecko
        );
        assert_eq!(
            Browser::from_user_agent(
                "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Safari/605.1.15"
            ),
            Browser::WebKit
        );
        assert_eq!(
            Browser::from_user_agent(
                "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36"
            ),
            Browser::Chromium
        );
        // Chrome on iOS is WebKit.
        assert_eq!(
            Browser::from_user_agent(
                "Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) CriOS/130.0.0.0 Mobile/15E148 Safari/604.1"
            ),
            Browser::WebKit
        );
    }
}

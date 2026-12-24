//! What a shell knows of the game's build and of this device for a bug
//! report (Settings → General → Troubleshooting's diagnostics; plan
//! `steam`): facts in fixed fields, worded by
//! the UI. Nothing here is a name, a path or an id: the audio output and
//! the display are their settings (a rate, a latency, a channel count, a
//! refresh rate), never their names, and the system is its name and
//! version as the platform reports them. A field the shell does not know
//! is `None`, left out of the report rather than guessed.

/// Which shell the game runs in.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum Shell {
    #[default]
    Web,
    Desktop,
}

/// What draws the game.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Graphics {
    WebGpu,
    WebGl2,
    Metal,
    Vulkan,
    Dx12,
    Gl,
    /// A backend of no other name here.
    Other,
}

impl Graphics {
    /// Its name as its makers write it.
    pub fn name(self) -> &'static str {
        match self {
            Graphics::WebGpu => "WebGPU",
            Graphics::WebGl2 => "WebGL 2",
            Graphics::Metal => "Metal",
            Graphics::Vulkan => "Vulkan",
            Graphics::Dx12 => "Direct3D 12",
            Graphics::Gl => "OpenGL",
            Graphics::Other => "other",
        }
    }
}

/// The sound output's settings, as the shell opened it (never its name).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AudioFacts {
    /// Sample rate, Hz.
    pub rate_hz: Option<u32>,
    /// Output channels.
    pub channels: Option<u32>,
    /// Output latency as the shell reckons it, milliseconds.
    pub output_latency_ms: Option<f64>,
    /// That latency's parts and what is taken off a press's time; `None`
    /// where no output is known.
    pub delay: Option<Delay>,
}

/// The parts a shell's output latency is made of, each as it is told to
/// the shell, and `taken_off_ms`, what judging really takes off a press's
/// time for them: the two differ where a browser's or a system's figures
/// do not hold. Milliseconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Delay {
    /// Known once the output has played.
    Unmeasured,
    /// The browser's `baseLatency` and `outputLatency`.
    Web {
        base_ms: f64,
        output_ms: f64,
        taken_off_ms: f64,
    },
    /// CoreAudio's: the buffer, the safety offset, and the device's
    /// latency with its stream's.
    CoreAudio {
        buffer_ms: f64,
        safety_ms: f64,
        device_ms: f64,
        taken_off_ms: f64,
    },
    /// Another system's one figure, all it tells.
    Whole { output_ms: f64, taken_off_ms: f64 },
}

/// What a shell tells the diagnostics.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    pub shell: Shell,
    /// The game's version (`CARGO_PKG_VERSION`).
    pub version: String,
    /// The build's profile (desktop's `debug`, `desktop`, `release`).
    pub profile: Option<String>,
    /// The operating system and its version, as the platform reports them
    /// ("macOS 26.1", "Windows 11 (build 26100)", the web's "macOS" alone:
    /// browsers freeze theirs).
    pub system: Option<String>,
    /// The processor's architecture (`aarch64`, `x86_64`).
    pub architecture: Option<String>,
    /// The browser and its major version (the web's: "Firefox 146").
    pub browser: Option<String>,
    pub graphics: Option<Graphics>,
    pub audio: AudioFacts,
    /// The display's refresh rate, Hz, where the shell knows it (the
    /// system's on desktop; on the web, as a play measured it).
    pub refresh_hz: Option<f64>,
}

/// The system's name in a browser's User-Agent, by its family alone (the
/// versions browsers write there are frozen): `None` where it says none
/// known. `touch_points` tells an iPad asking for desktop pages from a
/// Mac.
pub fn web_system(user_agent: &str, touch_points: u32) -> Option<&'static str> {
    let has = |s: &str| user_agent.contains(s);
    Some(if has("iPhone") || has("iPod") {
        "iOS"
    } else if has("iPad") || (has("Macintosh") && touch_points > 1) {
        "iPadOS"
    } else if has("Android") {
        "Android"
    } else if has("CrOS") {
        "ChromeOS"
    } else if has("Windows") {
        "Windows"
    } else if has("Macintosh") || has("Mac OS X") {
        "macOS"
    } else if has("Linux") || has("X11") {
        "Linux"
    } else {
        return None;
    })
}

/// The browser in a User-Agent and its major version ("Firefox 146"),
/// `None` where it is none of the browsers named here.
pub fn web_browser(user_agent: &str) -> Option<String> {
    // The most particular first: Edge and Opera say Chrome too, Chrome
    // says Safari, every iOS browser is Safari's engine under its own
    // word.
    const BROWSERS: [(&str, &str); 8] = [
        ("Edg/", "Edge"),
        ("EdgiOS/", "Edge"),
        ("OPR/", "Opera"),
        ("FxiOS/", "Firefox"),
        ("Firefox/", "Firefox"),
        ("CriOS/", "Chrome"),
        ("Chrome/", "Chrome"),
        ("Version/", "Safari"),
    ];
    BROWSERS.iter().find_map(|(token, name)| {
        let at = user_agent.find(token)? + token.len();
        let major: String = user_agent[at..]
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        if *token == "Version/" && !user_agent.contains("Safari/") {
            return None;
        }
        (!major.is_empty() && major.len() <= 4).then(|| format!("{name} {major}"))
    })
}

/// Linux's distribution from `/etc/os-release`'s text: its `NAME` and
/// `VERSION_ID` ("Ubuntu 24.04"), `None` without a name.
pub fn os_release(text: &str) -> Option<String> {
    let value = |key: &str| {
        text.lines().find_map(|l| {
            let v = l.strip_prefix(key)?.strip_prefix('=')?;
            let v = v.trim().trim_matches('"').trim_matches('\'').trim();
            (!v.is_empty()).then(|| v.to_string())
        })
    };
    let name = value("NAME")?;
    // A line of system data, never more than a line's worth.
    if name.len() > 64 || name.chars().any(char::is_control) {
        return None;
    }
    Some(match value("VERSION_ID").filter(|v| v.len() <= 32) {
        Some(version) => format!("{name} {version}"),
        None => name,
    })
}

/// Windows by the version numbers it reports: "Windows 11 (build
/// 26100)". Windows 11 still calls itself 10.0 and is told from Windows
/// 10 by its build alone, its first being 22000; any other version is
/// said by its own numbers.
pub fn windows(major: u32, minor: u32, build: u32) -> String {
    match (major, minor) {
        (10, 0) if build >= 22000 => format!("Windows 11 (build {build})"),
        (10, 0) => format!("Windows 10 (build {build})"),
        _ => format!("Windows {major}.{minor} (build {build})"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_browser_is_named_by_its_own_word_and_major_version() {
        let cases = [
            (
                "Mozilla/5.0 (Macintosh; Intel Mac OS X 10.15; rv:146.0) Gecko/20100101 Firefox/146.0",
                Some("Firefox 146"),
                Some("macOS"),
            ),
            (
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/141.0.0.0 Safari/537.36",
                Some("Chrome 141"),
                Some("Windows"),
            ),
            (
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/141.0.0.0 Safari/537.36 Edg/141.0.0.0",
                Some("Edge 141"),
                Some("Windows"),
            ),
            (
                "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15",
                Some("Safari 26"),
                Some("macOS"),
            ),
            (
                "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) CriOS/141.0 Mobile/15E148 Safari/604.1",
                Some("Chrome 141"),
                Some("iOS"),
            ),
            (
                "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) HeadlessChrome/141.0.0.0 Safari/537.36",
                Some("Chrome 141"),
                Some("Linux"),
            ),
            ("Something else", None, None),
        ];
        for (ua, browser, system) in cases {
            assert_eq!(web_browser(ua).as_deref(), browser, "{ua}");
            assert_eq!(web_system(ua, 0), system, "{ua}");
        }
        assert_eq!(
            web_system("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)", 5),
            Some("iPadOS")
        );
    }

    #[test]
    fn os_release_gives_the_name_and_version_alone() {
        let text = "PRETTY_NAME=\"Ubuntu 24.04.1 LTS\"\nNAME=\"Ubuntu\"\nVERSION_ID=\"24.04\"\nHOME_URL=\"https://example.invalid/\"\n";
        assert_eq!(os_release(text).as_deref(), Some("Ubuntu 24.04"));
        assert_eq!(
            os_release("NAME=Arch Linux\nBUILD_ID=rolling\n").as_deref(),
            Some("Arch Linux")
        );
        assert_eq!(os_release("ID=x\n"), None);
    }

    #[test]
    fn windows_is_named_by_its_build() {
        assert_eq!(windows(10, 0, 19045), "Windows 10 (build 19045)");
        assert_eq!(windows(10, 0, 21999), "Windows 10 (build 21999)");
        assert_eq!(windows(10, 0, 22000), "Windows 11 (build 22000)");
        assert_eq!(windows(10, 0, 26100), "Windows 11 (build 26100)");
        assert_eq!(windows(6, 3, 9600), "Windows 6.3 (build 9600)");
        assert_eq!(windows(11, 0, 30000), "Windows 11.0 (build 30000)");
    }
}

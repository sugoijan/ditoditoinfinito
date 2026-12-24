//! What desktop tells Settings' Diagnostics (`ddi_platform::diagnostics`):
//! the build, the system's name and version as it reports them, the
//! window's graphics backend and its display's refresh rate as the shell
//! last saw them, and the sound output's settings. Never a device's
//! name, a path or an id: the sound device's name stays in
//! [`crate::audio::StreamInfo`], unread here.

use std::sync::Mutex;

use ddi_platform::diagnostics::{AudioFacts, Facts, Graphics, Shell};

/// The window's backend and its display's refresh rate (Hz), as the
/// shell last saw them.
static SEEN: Mutex<(Option<Graphics>, Option<f64>)> = Mutex::new((None, None));

/// What draws the game, by the window's graphics backend `backend`
/// (Diagnostics' fact and the usage report's word,
/// `crate::online::set_gpu`).
pub fn graphics_of(backend: wgpu::Backend) -> Graphics {
    match backend {
        wgpu::Backend::Metal => Graphics::Metal,
        wgpu::Backend::Vulkan => Graphics::Vulkan,
        wgpu::Backend::Dx12 => Graphics::Dx12,
        wgpu::Backend::Gl => Graphics::Gl,
        _ => Graphics::Other,
    }
}

/// The window's graphics backend, once its device is made.
pub fn set_graphics(backend: wgpu::Backend) {
    let graphics = graphics_of(backend);
    if let Ok(mut seen) = SEEN.lock() {
        seen.0 = Some(graphics);
    }
}

/// The window's display's refresh rate as the system says it (`None`:
/// it says none).
pub fn set_refresh(hz: Option<f64>) {
    if let Ok(mut seen) = SEEN.lock() {
        seen.1 = hz.filter(|hz| hz.is_finite() && *hz > 0.0);
    }
}

/// The facts now, the sound output's from `audio` where one runs.
pub fn facts(audio: Option<&crate::audio::Audio>) -> Facts {
    let (graphics, refresh_hz) = SEEN.lock().map_or((None, None), |s| *s);
    Facts {
        shell: Shell::Desktop,
        version: env!("CARGO_PKG_VERSION").into(),
        profile: Some(env!("DDI_BUILD_PROFILE").into()).filter(|p: &String| !p.is_empty()),
        system: system(),
        architecture: Some(std::env::consts::ARCH.into()),
        browser: None,
        graphics,
        audio: audio.map(sound).unwrap_or_default(),
        refresh_hz,
    }
}

/// The sound output's rate, channels, latency (its nominal one, as its
/// fingerprint has it, where it runs) and that latency's parts.
fn sound(audio: &crate::audio::Audio) -> AudioFacts {
    let Some(info) = audio.info() else {
        return AudioFacts::default();
    };
    let latency = audio.fingerprint().and_then(|f| match f.facts {
        ddi_platform::DeviceFacts::Audio { latency_ms, .. } => Some(f64::from(latency_ms)),
        _ => None,
    });
    AudioFacts {
        rate_hz: Some(info.rate),
        channels: Some(u32::from(info.channels)),
        output_latency_ms: latency,
        delay: audio.delay(),
    }
}

/// The system and its version as it reports them ("macOS 26.1", "Ubuntu
/// 24.04", "Windows 11 (build 26100)").
fn system() -> Option<String> {
    #[cfg(target_os = "macos")]
    {
        Some(match mac_version() {
            Some(v) => format!("macOS {v}"),
            None => "macOS".into(),
        })
    }
    #[cfg(target_os = "linux")]
    {
        Some(
            std::fs::read_to_string("/etc/os-release")
                .ok()
                .and_then(|t| ddi_platform::diagnostics::os_release(&t))
                .unwrap_or_else(|| "Linux".into()),
        )
    }
    #[cfg(target_os = "windows")]
    {
        Some(windows_version().unwrap_or_else(|| "Windows".into()))
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
    {
        Some(std::env::consts::OS.into())
    }
}

/// macOS's product version (`kern.osproductversion`: "26.1").
#[cfg(target_os = "macos")]
fn mac_version() -> Option<String> {
    let mut buf = [0u8; 32];
    let mut len = buf.len();
    // SAFETY: a NUL-terminated name, a buffer of `len` bytes and its
    // length, which the call sets to what it wrote.
    let status = unsafe {
        libc::sysctlbyname(
            c"kern.osproductversion".as_ptr(),
            buf.as_mut_ptr().cast(),
            &mut len,
            std::ptr::null_mut(),
            0,
        )
    };
    if status != 0 || len == 0 || len > buf.len() {
        return None;
    }
    let text = std::str::from_utf8(&buf[..len])
        .ok()?
        .trim_end_matches('\0')
        .trim();
    (!text.is_empty() && text.chars().all(|c| c.is_ascii_digit() || c == '.'))
        .then(|| text.to_string())
}

/// Windows' version as the kernel has it (`RtlGetVersion`: `GetVersionEx`
/// tells a program without a manifest for it an older one).
#[cfg(target_os = "windows")]
fn windows_version() -> Option<String> {
    use windows_sys::Wdk::System::SystemServices::RtlGetVersion;
    use windows_sys::Win32::System::SystemInformation::OSVERSIONINFOW;
    let mut version = OSVERSIONINFOW {
        dwOSVersionInfoSize: size_of::<OSVERSIONINFOW>() as u32,
        ..Default::default()
    };
    // SAFETY: a structure of the size it says, which the call fills.
    let status = unsafe { RtlGetVersion(&raw mut version) };
    (status >= 0).then(|| {
        ddi_platform::diagnostics::windows(
            version.dwMajorVersion,
            version.dwMinorVersion,
            version.dwBuildNumber,
        )
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_system_is_named_with_no_one_in_it() {
        let system = super::system().expect("a system");
        #[cfg(target_os = "macos")]
        assert!(system.starts_with("macOS"), "{system}");
        #[cfg(target_os = "windows")]
        assert!(system.contains(" (build "), "{system}");
        let facts = super::facts(None);
        assert_eq!(
            facts.audio,
            ddi_platform::diagnostics::AudioFacts::default()
        );
        assert!(facts.architecture.is_some());
    }
}

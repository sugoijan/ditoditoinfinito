//! FFmpeg's messages on stderr without what a movie wrote into them
//! (round FU). At the level the helper keeps, errors, FFmpeg's demuxers
//! and decoders still interpolate a file's own text: a line of an
//! `ffmetadata` file ("Expected chapter start timestamp, found %s."), a
//! Matroska mapping's name, an MCC file's time code rate, an ID3 frame's
//! key, a FITS header's keywords, a QuickTime reference's path. So each
//! message is written as FFmpeg's own words alone, its format with the
//! values left out, after the component that said it (a format's or a
//! codec's name from FFmpeg's own tables); the game logs these lines
//! (`crates/desktop/src/video/helper.rs`).

use std::cell::Cell;
use std::ffi::{CStr, c_char, c_int, c_void};
use std::io::Write;

/// The start of FFmpeg's `AVClass`, which every context FFmpeg logs from
/// begins with a pointer to (its layout is FFmpeg's public, stable ABI).
#[repr(C)]
struct AvClass {
    class_name: *const c_char,
    item_name: Option<unsafe extern "C" fn(*mut c_void) -> *const c_char>,
}

/// FFmpeg's log callback's type. Its `va_list` is never read, so it is
/// taken as a pointer: what every target passes it as (an array that
/// decays, a pointer, or on AArch64 Linux a structure passed by address).
pub type Callback = unsafe extern "C" fn(*mut c_void, c_int, *const c_char, *mut c_void);

thread_local! {
    /// The last message this thread wrote did not end its line (FFmpeg
    /// writes some lines in parts): the next part takes no prefix.
    static MID_LINE: Cell<bool> = const { Cell::new(false) };
}

/// TESTS ONLY: where the lines go instead of stderr.
#[cfg(test)]
type Sink = fn(&[u8]);
#[cfg(test)]
static SINK: std::sync::Mutex<Option<Sink>> = std::sync::Mutex::new(None);

/// The callback the helper installs (`av_log_set_callback`): a message at
/// FFmpeg's level or more severe written as its format alone.
///
/// # Safety
///
/// Called by FFmpeg: `avcl` null or a context starting with its class,
/// `fmt` null or a C string.
pub unsafe extern "C" fn formats_only(
    avcl: *mut c_void,
    level: c_int,
    fmt: *const c_char,
    _values: *mut c_void,
) {
    // The level's low byte (the rest is FFmpeg's tint), as its own
    // callback reads it.
    // SAFETY: a plain getter.
    if fmt.is_null() || (level & 0xff) > unsafe { crate::ffi::av_log_get_level() } {
        return;
    }
    // SAFETY: FFmpeg's format strings are C strings of its own.
    let fmt = unsafe { CStr::from_ptr(fmt) }.to_bytes();
    // SAFETY: as the function says.
    let component = unsafe { component(avcl) };
    let mid = MID_LINE.with(|m| m.replace(!fmt.ends_with(b"\n")));
    let out = line(component, fmt, mid);
    #[cfg(test)]
    if let Some(sink) = *SINK.lock().unwrap_or_else(|e| e.into_inner()) {
        sink(&out);
        return;
    }
    let _ = std::io::stderr().write_all(&out);
}

/// The name of what logs: its item name (a format's or a codec's name,
/// from FFmpeg's tables), else its class's.
///
/// # Safety
///
/// `avcl` null or a context starting with a pointer to its class.
unsafe fn component<'a>(avcl: *mut c_void) -> Option<&'a [u8]> {
    if avcl.is_null() {
        return None;
    }
    // SAFETY: FFmpeg's contract for a logging context.
    let class = unsafe { *(avcl as *const *const AvClass) };
    if class.is_null() {
        return None;
    }
    // SAFETY: a class FFmpeg defined.
    let class = unsafe { &*class };
    let name = match class.item_name {
        // SAFETY: its own context.
        Some(item) => unsafe { item(avcl) },
        None => class.class_name,
    };
    // SAFETY: FFmpeg's names are static C strings.
    (!name.is_null()).then(|| unsafe { CStr::from_ptr(name) }.to_bytes())
}

/// A message's line as written: `[component] ` where a line starts, then
/// the format as FFmpeg wrote it (its `%s`, `%d`… standing for values
/// never shown).
pub fn line(component: Option<&[u8]>, fmt: &[u8], mid_line: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(fmt.len() + 32);
    if !mid_line && let Some(c) = component {
        out.push(b'[');
        out.extend_from_slice(c);
        out.extend_from_slice(b"] ");
    }
    out.extend_from_slice(fmt);
    out
}

/// TESTS ONLY: the lines go to `sink` (`None`: stderr again).
#[cfg(test)]
pub fn set_sink(sink: Option<Sink>) {
    *SINK.lock().unwrap_or_else(|e| e.into_inner()) = sink;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    static SEEN: Mutex<Vec<u8>> = Mutex::new(Vec::new());

    fn keep(bytes: &[u8]) {
        SEEN.lock().unwrap().extend_from_slice(bytes);
    }

    #[test]
    fn a_line_is_its_component_then_its_format() {
        assert_eq!(
            line(Some(b"matroska,webm"), b"name \"%s\"\n", false),
            b"[matroska,webm] name \"%s\"\n"
        );
        // A line's second part: no prefix.
        assert_eq!(line(Some(b"mpeg2video"), b"%c", true), b"%c");
        assert_eq!(line(None, b"x %d\n", false), b"x %d\n");
    }

    /// A movie that is an `ffmetadata` file (FFmpeg probes by content,
    /// whatever its name says) whose chapter has a line of its own
    /// instead of its start: the demuxer says the line at the errors'
    /// level ("Expected chapter start timestamp, found %s."). Written
    /// as FFmpeg's own callback writes it, the line is the file's text
    /// (what the helper wrote before round FU); written by
    /// [`formats_only`], its format alone. And nothing under FFmpeg's
    /// level (the helper's, `main`'s: errors) is written at all.
    #[test]
    fn the_text_a_movie_gave_is_never_written() {
        static MOVIE: &[u8] = b";FFMETADATA1\n[CHAPTER]\ntitle of a private song\n";
        unsafe extern "C" fn read(_: *mut c_void, offset: u64, buf: *mut u8, len: c_int) -> c_int {
            let from = (offset as usize).min(MOVIE.len());
            let n = (len.max(0) as usize).min(MOVIE.len() - from);
            // SAFETY: FFmpeg's buffer holds `len` bytes.
            unsafe { std::ptr::copy_nonoverlapping(MOVIE[from..].as_ptr(), buf, n) };
            n as c_int
        }
        /// FFmpeg's own callback's line (`av_log_default_callback`
        /// formats it so before writing it to stderr).
        unsafe extern "C" fn as_ffmpeg_writes(
            avcl: *mut c_void,
            level: c_int,
            fmt: *const c_char,
            values: *mut c_void,
        ) {
            // SAFETY: a plain getter.
            if (level & 0xff) > unsafe { crate::ffi::av_log_get_level() } {
                return;
            }
            let mut line = [0 as c_char; 1024];
            let mut prefix: c_int = 1;
            // SAFETY: FFmpeg's arguments passed on, a buffer of its size.
            unsafe {
                crate::ffi::av_log_format_line2(avcl, level, fmt, values, line.as_mut_ptr(), 1024, &mut prefix);
                keep(CStr::from_ptr(line.as_ptr()).to_bytes());
            }
        }
        let open = || {
            // SAFETY: the shim's own entry points, as `main` calls them.
            unsafe {
                let v = crate::ffi::ddi_open_io(std::ptr::null_mut(), MOVIE.len() as u64, c"1.mp4".as_ptr());
                if !v.is_null() {
                    crate::ffi::ddi_close(v);
                }
            }
            taken()
        };
        // SAFETY: plain setters, as `main` calls them.
        unsafe {
            crate::ffi::ddi_io_set_read(read);
            crate::ffi::av_log_set_level(crate::ffi::AV_LOG_ERROR);
            crate::ffi::av_log_set_callback(Some(as_ffmpeg_writes));
        }
        let before = open();
        assert!(before.contains("found title of a private song."), "{before}");
        // SAFETY: as above.
        unsafe { crate::ffi::av_log_set_callback(Some(formats_only)) };
        set_sink(Some(keep));
        let now = open();
        assert!(
            now.contains("[ffmetadata] Expected chapter start timestamp, found %s.\n"),
            "{now}"
        );
        assert!(!now.contains("private"), "{now}");
        // Under the level: nothing.
        // SAFETY: a C format and its argument, as FFmpeg's own calls.
        unsafe {
            crate::ffi::av_log(
                std::ptr::null_mut(),
                crate::ffi::AV_LOG_WARNING,
                c"Skip ('%s')\n".as_ptr(),
                c"warned".as_ptr(),
            );
        }
        set_sink(None);
        assert_eq!(taken(), "");
    }

    /// What was kept, taken.
    fn taken() -> String {
        String::from_utf8_lossy(&std::mem::take(&mut *SEEN.lock().unwrap())).into_owned()
    }
}

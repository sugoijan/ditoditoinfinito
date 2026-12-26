//! What desktop asks of the system: links opened by its own command (no
//! extra crate), files picked through rfd, text through arboard.

use std::process::Command;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};

/// `f` run on a thread of its own named `name`: what it gives comes
/// through the receiver, after which `wake` tells the loop to look.
/// A thread the system would not start: a receiver that never gives
/// (`Disconnected`).
pub fn background<T: Send + 'static>(
    name: &str,
    wake: Option<Arc<dyn Fn() + Send + Sync>>,
    f: impl FnOnce() -> T + Send + 'static,
) -> Receiver<T> {
    spawn_waking(name, wake, f).unwrap_or_else(|_| mpsc::channel().1)
}

/// `f` run on a thread of its own named `name`: what it gives comes
/// through the receiver; the system's refusal to start the thread, for a
/// caller with another way.
pub fn thread<T: Send + 'static>(name: &str, f: impl FnOnce() -> T + Send + 'static) -> std::io::Result<Receiver<T>> {
    spawn_waking(name, None, f)
}

pub fn spawn_waking<T: Send + 'static>(
    name: &str,
    wake: Option<Arc<dyn Fn() + Send + Sync>>,
    f: impl FnOnce() -> T + Send + 'static,
) -> std::io::Result<Receiver<T>> {
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new().name(name.into()).spawn(move || {
        let _ = tx.send(f());
        if let Some(w) = wake {
            w();
        }
    })?;
    Ok(rx)
}

/// A thread of its own named `name` that stays, `answer` run on it for
/// each job sent, in turn: what it gives comes through the receiver, after
/// which `wake` tells the loop to look. It ends with the jobs' sender, or
/// at the first answer nobody listens for; the system's refusal to start
/// it, for a caller with another way.
pub fn answering<J: Send + 'static, A: Send + 'static>(
    name: &str,
    wake: Option<Arc<dyn Fn() + Send + Sync>>,
    mut answer: impl FnMut(J) -> A + Send + 'static,
) -> std::io::Result<(Sender<J>, Receiver<A>)> {
    let (jobs, take) = mpsc::channel();
    let (give, answers) = mpsc::channel();
    std::thread::Builder::new()
        .name(name.into())
        .spawn(move || {
            for job in take {
                if give.send(answer(job)).is_err() {
                    return;
                }
                if let Some(w) = &wake {
                    w();
                }
            }
        })?;
    Ok((jobs, answers))
}

/// Whether the system asks for reduced motion (round PX-M): macOS's
/// Reduce motion (`NSWorkspace`'s `accessibilityDisplayShouldReduceMotion`),
/// Windows' "Animation effects" off (`SPI_GETCLIENTAREAANIMATION`); `None`
/// where it cannot be asked (Linux: its desktops' settings are behind
/// D-Bus, which the game does not speak). Read through
/// [`crate::shell::read_system_motion`], never by a test.
pub fn system_reduces_motion() -> Option<bool> {
    #[cfg(target_os = "macos")]
    {
        let workspace = objc2_app_kit::NSWorkspace::sharedWorkspace();
        Some(workspace.accessibilityDisplayShouldReduceMotion())
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW};
        let mut animations: windows_sys::core::BOOL = 0;
        // SAFETY: the action writes one BOOL where it is pointed.
        let read = unsafe {
            SystemParametersInfoW(
                SPI_GETCLIENTAREAANIMATION,
                0,
                (&raw mut animations).cast(),
                0,
            )
        };
        (read != 0).then_some(animations == 0)
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        None
    }
}

/// Opens `url` in the system's browser; a link relative to the site (the
/// credits' `video/…` files, served next to the web app) as the file it
/// is built from in this checkout (`target/…`), when it is there.
pub fn open_url(url: &str) -> Result<(), String> {
    let web = url.starts_with("https://") || url.starts_with("http://");
    let url = if web {
        url.to_string()
    } else {
        local_file(url)
            .ok_or_else(|| format!("not on this machine: {url}"))?
            .to_string_lossy()
            .into_owned()
    };
    let url = url.as_str();
    let mut cmd = if cfg!(target_os = "macos") {
        Command::new("open")
    } else if cfg!(windows) {
        let mut c = Command::new("rundll32");
        c.arg("url.dll,FileProtocolHandler");
        c
    } else {
        Command::new("xdg-open")
    };
    let mut child = cmd.arg(url).spawn().map_err(|e| e.to_string())?;
    // Reaped once it is done (the command hands the link over and quits).
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

thread_local! {
    /// The folders [`open_folder`] showed, where a test records them
    /// instead of opening the system's file browser ([`record_opened`]).
    static OPENED: std::cell::RefCell<Option<Vec<std::path::PathBuf>>> =
        const { std::cell::RefCell::new(None) };
}

/// From now on [`open_folder`] records the folders it is asked to show
/// on this thread instead of opening the file browser (tests), and
/// [`take_opened`] hands them over.
pub fn record_opened() {
    OPENED.with(|o| *o.borrow_mut() = Some(Vec::new()));
}

/// The folders recorded since [`record_opened`] (or the last take).
pub fn take_opened() -> Vec<std::path::PathBuf> {
    OPENED.with(|o| o.borrow_mut().as_mut().map(std::mem::take).unwrap_or_default())
}

/// Shows folder `dir` in the system's file browser (Finder, Explorer,
/// the desktop's own through `xdg-open`), made first where it is missing.
pub fn open_folder(dir: &std::path::Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let recorded = OPENED.with(|o| {
        o.borrow_mut()
            .as_mut()
            .map(|list| list.push(dir.to_path_buf()))
            .is_some()
    });
    if recorded {
        return Ok(());
    }
    let mut cmd = if cfg!(target_os = "macos") {
        Command::new("open")
    } else if cfg!(windows) {
        Command::new("explorer")
    } else {
        Command::new("xdg-open")
    };
    let mut child = cmd.arg(dir).spawn().map_err(|e| e.to_string())?;
    // Reaped once it is done (the command hands the folder over and quits).
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

/// Where a site-relative link's file is in this checkout: the site's
/// files are built under `target/` (`target/video/…` is served as
/// `video/…`), the rest as they are in the repository.
fn local_file(link: &str) -> Option<std::path::PathBuf> {
    if link.contains("://") || link.starts_with('/') || link.split('/').any(|p| p == "..") {
        return None;
    }
    let link = link.split(['#', '?']).next().unwrap_or(link);
    [
        std::path::Path::new("target").join(link),
        std::path::Path::new("target/credits").join(link),
        std::path::PathBuf::from(link),
    ]
    .into_iter()
    .find(|p| p.is_file())
    .and_then(|p| p.canonicalize().ok())
}

thread_local! {
    /// The system pointer is hidden for the theme's own (`Shell::set_native_cursor`).
    static POINTER_HIDDEN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The shell hid the system pointer for the theme's, or showed it again.
pub fn set_pointer_hidden(hidden: bool) {
    POINTER_HIDDEN.with(|h| h.set(hidden));
}

/// A system dialog, with the system pointer shown while it is open. On
/// macOS the theme's pointer hides it for the whole app (`NSCursor::hide`),
/// the dialog's window too, and the dialog runs inside the event that
/// opened it, before a blur or a leave could show it again.
pub fn dialog<T>(open: impl FnOnce() -> T) -> T {
    #[cfg(target_os = "macos")]
    if POINTER_HIDDEN.with(|h| h.get()) {
        objc2_app_kit::NSCursor::unhide();
        let out = open();
        objc2_app_kit::NSCursor::hide();
        return out;
    }
    open()
}

thread_local! {
    /// What the next pickers return instead of asking (tests).
    static PICKED: std::cell::RefCell<std::collections::VecDeque<Vec<std::path::PathBuf>>> =
        const { std::cell::RefCell::new(std::collections::VecDeque::new()) };
    /// Where the next [`save_zip`] saves instead of asking (tests).
    static SAVED: std::cell::RefCell<Option<Option<std::path::PathBuf>>> =
        const { std::cell::RefCell::new(None) };
}

/// Makes the next [`pick`] or [`pick_recordings`] return `picked` without
/// a dialog (tests).
pub fn inject_picked(picked: Vec<std::path::PathBuf>) {
    PICKED.with(|p| p.borrow_mut().push_back(picked));
}

/// Makes the next [`save_zip`] return `path` without a dialog (tests;
/// `None`: as if cancelled).
pub fn inject_saved(path: Option<std::path::PathBuf>) {
    SAVED.with(|p| *p.borrow_mut() = Some(path));
}

/// Files (or a folder) the player picks; none when cancelled.
pub fn pick(folder: bool) -> Vec<std::path::PathBuf> {
    if let Some(picked) = PICKED.with(|p| p.borrow_mut().pop_front()) {
        return picked;
    }
    let dialog = rfd::FileDialog::new();
    if folder {
        self::dialog(|| dialog.pick_folder()).into_iter().collect()
    } else {
        // Packs come as zips (folders through the folder picker).
        let dialog = dialog.add_filter(
            ddi_l10n::msg::shell::file_zips().as_str(),
            &["zip", "ZIP", "smzip", "SMZIP"],
        );
        self::dialog(|| dialog.pick_files()).unwrap_or_default()
    }
}

/// Recordings the player picks for a line of the announcer studio; none
/// when cancelled.
pub fn pick_recordings() -> Vec<std::path::PathBuf> {
    if let Some(picked) = PICKED.with(|p| p.borrow_mut().pop_front()) {
        return picked;
    }
    use ddi_library::announcer::draft::MORE_RECORDINGS;
    let extensions: Vec<String> = ddi_library::pack::AUDIO_EXTENSIONS
        .iter()
        .chain(&MORE_RECORDINGS)
        .flat_map(|e| [e.to_string(), e.to_ascii_uppercase()])
        .collect();
    dialog(|| {
        rfd::FileDialog::new()
            .add_filter(
                ddi_l10n::msg::shell::file_recordings().as_str(),
                &extensions,
            )
            .pick_files()
    })
    .unwrap_or_default()
}

/// Where the player saves the zip called `name` (the announcer studio's
/// export); `None` when cancelled.
pub fn save_zip(name: &str) -> Option<std::path::PathBuf> {
    if let Some(path) = SAVED.with(|p| p.borrow_mut().take()) {
        return path;
    }
    dialog(|| {
        rfd::FileDialog::new()
            .set_file_name(name)
            .add_filter(ddi_l10n::msg::shell::file_zips().as_str(), &["zip"])
            .save_file()
    })
}

thread_local! {
    /// What the next [`pick_music`] returns instead of asking (tests).
    static PICKED_MUSIC: std::cell::RefCell<Option<Option<std::path::PathBuf>>> =
        const { std::cell::RefCell::new(None) };
}

/// The music file the player picks for a new song (the chart editor's);
/// `None` when cancelled.
pub fn pick_music() -> Option<std::path::PathBuf> {
    if let Some(picked) = PICKED_MUSIC.with(|p| p.borrow_mut().take()) {
        return picked;
    }
    let extensions: Vec<String> = ddi_library::pack::AUDIO_EXTENSIONS
        .iter()
        .flat_map(|e| [e.to_string(), e.to_ascii_uppercase()])
        .collect();
    dialog(|| {
        rfd::FileDialog::new()
            .add_filter(ddi_l10n::msg::shell::file_music().as_str(), &extensions)
            .pick_file()
    })
}

/// Makes the next [`pick_music`] return `picked` without a dialog (tests;
/// `None`: as if cancelled).
pub fn inject_picked_music(picked: Option<std::path::PathBuf>) {
    PICKED_MUSIC.with(|p| *p.borrow_mut() = Some(picked));
}

pub fn copy(text: &str) -> Result<(), String> {
    arboard::Clipboard::new()
        .and_then(|mut c| c.set_text(text.to_string()))
        .map_err(|e| e.to_string())
}

pub fn paste() -> Option<String> {
    arboard::Clipboard::new().ok()?.get_text().ok()
}

/// Starts `command`, trying again while its executable is busy. Linux
/// refuses to run a file another process holds open for writing, and a
/// just-written file is held briefly by any child forked in between that
/// has not reached its exec yet (tests write stand-in helpers while other
/// tests start processes).
pub fn spawn(command: &mut Command) -> std::io::Result<std::process::Child> {
    let mut tries = 0;
    loop {
        match command.spawn() {
            Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy && tries < 10 => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(10 * tries));
            }
            spawned => return spawned,
        }
    }
}

/// Tests only: whether the file lock at `path` comes free (taken through
/// a descriptor of its own, then let go; a file not there holds none).
/// A child process another test starts holds every descriptor of this
/// one from its fork to its exec (the standard library forks for a
/// command with a `pre_exec`, as the video helper's; Linux's
/// `posix_spawn` too), and a lock with it, so a lock let go here may
/// still be held for that moment: blocked on until it is free, never
/// timed; only a lock never let go reaches the minute.
#[cfg(test)]
pub(crate) fn lock_comes_free(path: &std::path::Path) -> bool {
    let Ok(file) = std::fs::File::options().read(true).write(true).open(path) else {
        return !path.exists();
    };
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(file.lock().is_ok());
    });
    rx.recv_timeout(std::time::Duration::from_secs(60))
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// Its jobs answered in turn on one thread of its name, the loop woken
    /// after each; it ends with the jobs' sender, or once nobody listens.
    #[test]
    fn a_thread_that_stays_answers_each_job_and_ends_with_either_side() {
        let woken = Arc::new(AtomicUsize::new(0));
        let start = || {
            let w = woken.clone();
            let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
                w.fetch_add(1, Ordering::SeqCst);
            });
            let mut before = 0;
            super::answering("ddi-test-answers", Some(wake), move |job: usize| {
                before += 1;
                let thread = std::thread::current();
                (job, before, thread.name().map(str::to_owned))
            })
            .expect("a thread")
        };
        let (jobs, answers) = start();
        for job in [7, 5, 9] {
            jobs.send(job).unwrap();
        }
        drop(jobs);
        let name = Some("ddi-test-answers".to_owned());
        let want = [(7, 1), (5, 2), (9, 3)].map(|(j, n)| (j, n, name.clone()));
        // (Until the thread is gone, its last wake done.)
        assert_eq!(answers.iter().collect::<Vec<_>>(), want);
        assert_eq!(woken.load(Ordering::SeqCst), 3);
        let (jobs, answers) = start();
        drop(answers);
        while jobs.send(1).is_ok() {
            std::thread::yield_now();
        }
        assert_eq!(woken.load(Ordering::SeqCst), 3);
    }

    /// The system's reduced motion as this machine says it now (round
    /// PX-M): asked by hand only, since a test must not depend on it
    /// (`cargo test -p ddi-desktop --lib system_s_reduced_motion --
    /// --ignored --nocapture`); on macOS compare `defaults read
    /// com.apple.universalaccess reduceMotion`.
    #[test]
    #[ignore = "reads this machine's own setting"]
    fn prints_the_system_s_reduced_motion() {
        let read = super::system_reduces_motion();
        println!("system reduced motion: {read:?}");
        #[cfg(any(target_os = "macos", windows))]
        assert!(read.is_some());
    }
}

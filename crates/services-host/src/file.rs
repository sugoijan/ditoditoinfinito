//! The adapter's file, opened once and held: what is checked of it, what
//! the system's loader opens and what the system then holds in memory are
//! asked of that one opening, never of the path again, so that a file put
//! in its place meanwhile is not the one loaded. How far each system lets
//! that be true is the crate's documentation's.

use std::ffi::c_void;
use std::fs::File;
use std::path::{Path, PathBuf};

/// A file held open.
#[derive(Debug)]
pub(crate) struct Held {
    file: File,
    /// Which file it is: a path's file is another once replaced, this one
    /// is not.
    id: FileId,
}

impl Held {
    /// Opens the file at `path` itself: a link there is not followed (an
    /// error, or no file: [`Held::is_file`]).
    pub(crate) fn open(path: &Path) -> std::io::Result<Held> {
        let file = system::open(path)?;
        let id = system::id_of(&file)?;
        Ok(Held { file, id })
    }

    /// Whether it is a file: no folder, no link.
    pub(crate) fn is_file(&self) -> bool {
        self.file.metadata().is_ok_and(|m| m.is_file())
    }

    /// Where the system says the open file is; `None` where it cannot
    /// say.
    pub(crate) fn path(&self) -> Option<PathBuf> {
        system::path_of(&self.file)
    }

    /// The name to give the system's loader for this file, which is at
    /// `path`: on macOS and Linux the opening's own, which leads to this
    /// file whatever `path` names by now; on Windows `path`, which nobody
    /// can give another file while this one is held.
    pub(crate) fn loader_name(&self, path: &Path) -> PathBuf {
        system::loader_name(&self.file, path)
    }

    /// Whether the code at `address` was loaded from this file, as the
    /// system says; not so where it cannot say.
    pub(crate) fn holds(&self, address: *const c_void) -> bool {
        system::loaded_from(address) == Some(self.id)
    }
}

/// Whether the system's loader, asked to open `name`, would first open
/// another file its environment points it to: macOS's looks for the last
/// part of the name in the folders of `DYLD_LIBRARY_PATH` before the name
/// itself, and in those of `DYLD_FALLBACK_LIBRARY_PATH` after it. Any
/// answer but "nothing there" is yes.
#[cfg(target_os = "macos")]
pub(crate) fn stood_in_for(name: &Path, var: impl Fn(&str) -> Option<std::ffi::OsString>) -> bool {
    use std::io::ErrorKind;
    use std::os::unix::ffi::OsStrExt;
    let Some(leaf) = name.file_name() else {
        return true;
    };
    // The names tried: the leaf, and with each suffix the environment
    // asks for.
    let mut leaves = vec![leaf.to_os_string()];
    for suffix in var("DYLD_IMAGE_SUFFIX")
        .iter()
        .flat_map(|v| v.as_bytes().split(|b| *b == b':'))
    {
        let mut with = leaf.to_os_string();
        with.push(std::ffi::OsStr::from_bytes(suffix));
        leaves.push(with);
    }
    let there = |path: PathBuf| {
        !matches!(
            std::fs::symlink_metadata(path),
            Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory)
        )
    };
    [
        var("DYLD_LIBRARY_PATH"),
        var("DYLD_VERSIONED_LIBRARY_PATH"),
        // The loader's own where the variable is not set.
        Some(var("DYLD_FALLBACK_LIBRARY_PATH").unwrap_or_else(|| "/usr/local/lib:/usr/lib".into())),
    ]
    .iter()
    .flatten()
    .flat_map(|folders| folders.as_bytes().split(|b| *b == b':'))
    .filter(|folder| !folder.is_empty())
    .any(|folder| {
        let folder = Path::new(std::ffi::OsStr::from_bytes(folder));
        leaves.iter().any(|leaf| there(folder.join(leaf)))
    })
}

/// A file's device and number.
#[cfg(unix)]
type FileId = (u64, u64);

/// A file's volume and number.
#[cfg(windows)]
type FileId = (u32, u64);

#[cfg(unix)]
mod system {
    use super::*;
    use std::os::fd::AsRawFd;
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::{MetadataExt, OpenOptionsExt};

    pub(super) fn open(path: &Path) -> std::io::Result<File> {
        File::options()
            .read(true)
            // Not blocking: a pipe in the file's place would wait for a
            // writer.
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(path)
    }

    pub(super) fn id_of(file: &File) -> std::io::Result<FileId> {
        let m = file.metadata()?;
        Ok((m.dev(), m.ino()))
    }

    #[cfg(target_os = "macos")]
    pub(super) fn path_of(file: &File) -> Option<PathBuf> {
        let mut name = [0u8; libc::PATH_MAX as usize];
        // SAFETY: `F_GETPATH` writes a NUL-terminated path of at most
        // `PATH_MAX` bytes into the buffer given, ours and that long.
        if unsafe { libc::fcntl(file.as_raw_fd(), libc::F_GETPATH, name.as_mut_ptr()) } == -1 {
            return None;
        }
        let name = std::ffi::CStr::from_bytes_until_nul(&name).ok()?;
        Some(PathBuf::from(std::ffi::OsStr::from_bytes(name.to_bytes())))
    }

    #[cfg(target_os = "macos")]
    pub(super) fn loader_name(file: &File, _path: &Path) -> PathBuf {
        format!("/dev/fd/{}", file.as_raw_fd()).into()
    }

    /// The kernel's word on the file mapped at `address`, by its number:
    /// no name is asked, so none can be put in its place.
    #[cfg(target_os = "macos")]
    pub(super) fn loaded_from(address: *const c_void) -> Option<FileId> {
        /// `<sys/proc_info.h>`'s `proc_regionwithpathinfo`: a
        /// `proc_regioninfo` (counts and flags, 80 bytes, not read, then
        /// `pri_address` and `pri_size`) and the file mapped there.
        #[repr(C)]
        struct Region {
            counts: [u64; 10],
            address: u64,
            size: u64,
            file: libc::vnode_info_path,
        }
        const PROC_PIDREGIONPATHINFO: libc::c_int = 8;
        // SAFETY: plain data (integers and characters), for which all
        // zeros is a value.
        let mut region: Region = unsafe { std::mem::zeroed() };
        let size = size_of::<Region>() as libc::c_int;
        // SAFETY: the call reads nothing at `address`, which it looks up
        // among this process's mappings, and writes at most `size` bytes
        // into `region`, ours and that long.
        let written = unsafe {
            libc::proc_pidinfo(
                libc::getpid(),
                PROC_PIDREGIONPATHINFO,
                address as u64,
                (&raw mut region).cast(),
                size,
            )
        };
        // Where nothing is mapped at `address`, the kernel answers with the
        // next region above it, which says nothing of it.
        let inside = (address as u64)
            .checked_sub(region.address)
            .is_some_and(|into| into < region.size);
        let file = &region.file.vip_vi.vi_stat;
        // No file: memory of the process's own, or the system's libraries
        // it holds in one mapping.
        (written == size && inside && file.vst_ino != 0)
            .then_some((u64::from(file.vst_dev), file.vst_ino))
    }

    #[cfg(not(target_os = "macos"))]
    pub(super) fn path_of(file: &File) -> Option<PathBuf> {
        std::fs::read_link(own_name(file)).ok()
    }

    #[cfg(not(target_os = "macos"))]
    pub(super) fn loader_name(file: &File, _path: &Path) -> PathBuf {
        own_name(file)
    }

    /// The opening's own name, which leads to the open file itself, not
    /// to whatever its path names by now.
    #[cfg(not(target_os = "macos"))]
    fn own_name(file: &File) -> PathBuf {
        format!("/proc/self/fd/{}", file.as_raw_fd()).into()
    }

    /// The file by the name the loader holds the code at `address` under,
    /// which is the name it was opened by.
    #[cfg(not(target_os = "macos"))]
    pub(super) fn loaded_from(address: *const c_void) -> Option<FileId> {
        // SAFETY: `Dl_info` is plain data (integers and pointers), for
        // which all zeros is a value.
        let mut info: libc::Dl_info = unsafe { std::mem::zeroed() };
        // SAFETY: `dladdr` only looks `address` up among the images
        // loaded (it reads nothing at it) and writes `info`, ours.
        if unsafe { libc::dladdr(address, &mut info) } == 0 || info.dli_fname.is_null() {
            return None;
        }
        // SAFETY: `dli_fname` is a NUL-terminated string the loader keeps
        // while the image stays loaded, and no library the host opens is
        // unloaded; it is not kept past this call.
        let name = unsafe { std::ffi::CStr::from_ptr(info.dli_fname) };
        let name = Path::new(std::ffi::OsStr::from_bytes(name.to_bytes()));
        let m = std::fs::metadata(name).ok()?;
        Some((m.dev(), m.ino()))
    }
}

#[cfg(windows)]
mod system {
    use super::*;
    use std::os::windows::ffi::OsStringExt;
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Foundation::HMODULE;
    use windows_sys::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ,
        GetFileInformationByHandle, GetFinalPathNameByHandleW,
    };
    use windows_sys::Win32::System::LibraryLoader::{
        GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
        GetModuleFileNameW, GetModuleHandleExW,
    };

    /// Room for the longest path the system gives, in its units.
    const LONGEST: usize = 32_768;

    /// Shared for reading alone: while it is held, nobody can write the
    /// file, rename it, or delete it and put another in its place.
    pub(super) fn open(path: &Path) -> std::io::Result<File> {
        File::options()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
            .open(path)
    }

    pub(super) fn id_of(file: &File) -> std::io::Result<FileId> {
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        // SAFETY: the handle is open while `file` lives; `info` is ours
        // to write.
        if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok((
            info.dwVolumeSerialNumber,
            u64::from(info.nFileIndexHigh) << 32 | u64::from(info.nFileIndexLow),
        ))
    }

    /// `name`'s first `n` units as a path; `None` where the system failed
    /// (0) or cut it short (the whole buffer, or more than it).
    fn written(name: &[u16], n: u32) -> Option<PathBuf> {
        let n = n as usize;
        (n != 0 && n < name.len()).then(|| std::ffi::OsString::from_wide(&name[..n]).into())
    }

    pub(super) fn path_of(file: &File) -> Option<PathBuf> {
        let mut name = vec![0u16; LONGEST];
        // SAFETY: the handle is open while `file` lives; `name` is ours,
        // as long as the length given.
        let n = unsafe {
            GetFinalPathNameByHandleW(
                file.as_raw_handle(),
                name.as_mut_ptr(),
                name.len() as u32,
                0,
            )
        };
        written(&name, n)
    }

    pub(super) fn loader_name(_file: &File, path: &Path) -> PathBuf {
        path.to_path_buf()
    }

    pub(super) fn loaded_from(address: *const c_void) -> Option<FileId> {
        let mut module: HMODULE = std::ptr::null_mut();
        // SAFETY: with `FROM_ADDRESS` the name argument is an address
        // looked up among the modules loaded (nothing is read at it);
        // `module` is ours to write; `UNCHANGED_REFCOUNT` takes no
        // reference: no library the host opens is unloaded.
        let found = unsafe {
            GetModuleHandleExW(
                GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS
                    | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
                address.cast(),
                &mut module,
            )
        };
        if found == 0 || module.is_null() {
            return None;
        }
        let mut name = vec![0u16; LONGEST];
        // SAFETY: `name` is ours, as long as the length given; the system
        // writes at most that many units into it.
        let n = unsafe { GetModuleFileNameW(module, name.as_mut_ptr(), name.len() as u32) };
        id_of(&File::open(written(&name, n)?).ok()?).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::scratch;

    /// The system's own answer for code of this test is this test's
    /// executable, and no other file; for memory that is no library's,
    /// no file.
    #[test]
    fn the_code_of_a_file_is_told_from_another_files() {
        fn here() {}
        let exe = std::env::current_exe().unwrap();
        let held = Held::open(&exe.canonicalize().unwrap()).unwrap();
        assert!(held.holds(here as *const c_void));
        let dir = scratch("other-file");
        let copy = dir.join("copy");
        std::fs::copy(&exe, &copy).unwrap();
        assert!(!Held::open(&copy).unwrap().holds(here as *const c_void));
        let heap = Box::new(0u64);
        assert!(!held.holds((&raw const *heap).cast()));
    }

    /// The file held is the file opened, wherever it goes and whatever
    /// takes its place.
    #[cfg(unix)]
    #[test]
    fn a_held_file_stays_the_one_opened() {
        let dir = scratch("held");
        let path = dir.join("file");
        std::fs::write(&path, b"first").unwrap();
        let held = Held::open(&path).unwrap();
        assert!(held.is_file());
        assert_eq!(held.path().as_deref(), Some(path.as_path()));
        std::fs::write(dir.join("next"), b"second").unwrap();
        std::fs::rename(dir.join("next"), &path).unwrap();
        assert_eq!(
            std::fs::read(held.loader_name(&path)).unwrap(),
            b"first",
            "the loader is given the file opened"
        );
        assert_ne!(Held::open(&path).unwrap().id, held.id);
        // A link is not followed; a folder is no file.
        std::os::unix::fs::symlink(&path, dir.join("link")).unwrap();
        assert!(Held::open(&dir.join("link")).is_err());
        assert!(!Held::open(&dir).unwrap().is_file());
    }

    /// The folders macOS's loader looks in by a name's last part: a file
    /// there would be opened in the place of the one named, whichever
    /// variable names its folder; folders without one, and folders that
    /// are not there, are no matter.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_file_the_loader_would_take_instead_is_seen() {
        let dir = scratch("stood-in");
        let name = Path::new("/dev/fd/9");
        let set = |which: &'static str, value: String| {
            move |v: &str| match v {
                _ if v == which => Some(value.clone().into()),
                "DYLD_FALLBACK_LIBRARY_PATH" => Some("".into()),
                _ => None,
            }
        };
        let folders = format!("/no/such/folder::{}", dir.display());
        let vars = [
            "DYLD_LIBRARY_PATH",
            "DYLD_VERSIONED_LIBRARY_PATH",
            "DYLD_FALLBACK_LIBRARY_PATH",
        ];
        for var in vars {
            assert!(!stood_in_for(name, set(var, folders.clone())), "{var}");
        }
        std::fs::write(dir.join("9"), b"x").unwrap();
        for var in vars {
            assert!(stood_in_for(name, set(var, folders.clone())), "{var}");
        }
        assert!(!stood_in_for(
            Path::new("/dev/fd/8"),
            set(vars[0], folders.clone())
        ));
        // Under a suffix the environment asks for.
        let suffixed = |v: &str| match v {
            "DYLD_IMAGE_SUFFIX" => Some("_no:_debug".into()),
            "DYLD_LIBRARY_PATH" => Some(folders.clone().into()),
            _ => None,
        };
        assert!(!stood_in_for(Path::new("/dev/fd/8"), suffixed));
        std::fs::write(dir.join("8_debug"), b"x").unwrap();
        assert!(stood_in_for(Path::new("/dev/fd/8"), suffixed));
    }
}

//! Explicit local paths and a Windows kill-on-close Job Object. Not a sandbox.
use crate::{ioerr, R};
use sha2::{Digest, Sha256};
#[cfg(windows)]
use std::os::windows::{ffi::OsStrExt, fs::MetadataExt, io::AsRawHandle};
use std::{
    fs,
    io::Read,
    path::{Component, Path, PathBuf},
    process::Child,
};
#[cfg(windows)]
mod win {
    use std::ffi::c_void;
    pub type Handle = *mut c_void;
    #[repr(C)]
    pub struct Basic {
        pub process_time: i64,
        pub job_time: i64,
        pub flags: u32,
        pub min: usize,
        pub max: usize,
        pub active: u32,
        pub affinity: usize,
        pub priority: u32,
        pub scheduling: u32,
    }
    #[repr(C)]
    pub struct Io {
        pub read: u64,
        pub write: u64,
        pub other: u64,
        pub read_bytes: u64,
        pub write_bytes: u64,
        pub other_bytes: u64,
    }
    #[repr(C)]
    pub struct Extended {
        pub basic: Basic,
        pub io: Io,
        pub process_mem: usize,
        pub job_mem: usize,
        pub peak_process: usize,
        pub peak_job: usize,
    }
    #[link(name = "kernel32")]
    extern "system" {
        pub fn GetDriveTypeW(root: *const u16) -> u32;
        pub fn CreateJobObjectW(attributes: Handle, name: *const u16) -> Handle;
        pub fn SetInformationJobObject(job: Handle, kind: i32, info: Handle, len: u32) -> i32;
        pub fn AssignProcessToJobObject(job: Handle, process: Handle) -> i32;
        pub fn CloseHandle(handle: Handle) -> i32;
    }
}
pub fn sha(p: &Path) -> R<String> {
    let mut f = fs::File::open(p).map_err(ioerr)?;
    let mut digest = Sha256::new();
    let mut b = [0u8; 131072];
    loop {
        if crate::cancelled() {
            return Err("cancelled".into());
        }
        let n = f.read(&mut b).map_err(ioerr)?;
        if n == 0 {
            break;
        }
        digest.update(&b[..n]);
    }
    Ok(digest
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}
#[cfg(windows)]
fn ordinary(s: &std::ffi::OsStr) -> bool {
    let n = s.to_string_lossy();
    let stem = n.split('.').next().unwrap_or("").to_ascii_uppercase();
    !n.contains(':')
        && !n.ends_with('.')
        && !n.ends_with(' ')
        && !["CON", "NUL", "AUX", "PRN", "CONIN$", "CONOUT$"].contains(&stem.as_str())
        && !((stem.starts_with("COM") || stem.starts_with("LPT"))
            && ["1", "2", "3", "4", "5", "6", "7", "8", "9", "¹", "²", "³"].contains(&&stem[3..]))
}
pub fn local_existing(path: &Path, dir: bool) -> R<PathBuf> {
    if !crate::local(path) {
        return Err("remote or device paths not allowed".into());
    }
    // Reject parent traversal and reparse points on each original component; do not follow them.
    let original = if path.is_absolute() {
        path.to_owned()
    } else {
        std::env::current_dir().map_err(ioerr)?.join(path)
    };
    let mut prefix = PathBuf::new();
    #[cfg(windows)]
    {
        let mut comps = original.components();
        let first = comps.next().ok_or("missing drive")?;
        if let Component::Prefix(prefix_kind) = first {
            if !matches!(prefix_kind.kind(), std::path::Prefix::Disk(_)) {
                return Err("only normal drive paths accepted".into());
            }
        } else {
            return Err("normal drive path required".into());
        }
    }
    #[cfg(windows)]
    {
        let mut root = PathBuf::new();
        for component in original.components().take(2) {
            root.push(component.as_os_str());
        }
        let wide: Vec<u16> = root.as_os_str().encode_wide().chain(Some(0)).collect();
        let drive = unsafe { win::GetDriveTypeW(wide.as_ptr()) };
        if ![2, 3].contains(&drive) {
            return Err("only fixed/removable local drives supported".into());
        }
    }
    for component in original.components() {
        match component {
            Component::ParentDir => return Err("parent traversal not allowed".into()),
            Component::Normal(s) => {
                #[cfg(windows)]
                if !ordinary(s) {
                    return Err("alternate stream, device or aliased name rejected".into());
                }
                prefix.push(s);
                let meta = fs::symlink_metadata(&prefix).map_err(ioerr)?;
                if meta.file_type().is_symlink() {
                    return Err("symbolic links rejected".into());
                }
                #[cfg(windows)]
                if meta.file_attributes() & 0x400 != 0 {
                    return Err("reparse point rejected".into());
                }
            }
            _ => prefix.push(component.as_os_str()),
        }
    }
    let meta = fs::metadata(&original).map_err(ioerr)?;
    if (dir && !meta.is_dir()) || (!dir && !meta.is_file()) {
        return Err("expected regular local object".into());
    }
    Ok(original)
}
pub fn vacant(p: &Path) -> R<PathBuf> {
    let name = p.file_name().ok_or("output path required")?;
    #[cfg(windows)]
    if !ordinary(name) {
        return Err("alternate stream, device or aliased name rejected".into());
    }
    let parent = p
        .parent()
        .filter(|x| !x.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let full = local_existing(parent, true)?.join(name);
    if full.symlink_metadata().is_ok() {
        return Err("output must not exist".into());
    }
    Ok(full)
}
#[cfg(windows)]
pub struct Job(win::Handle);
#[cfg(windows)]
impl Job {
    pub fn attach(child: &Child) -> R<Self> {
        unsafe {
            let j = win::CreateJobObjectW(std::ptr::null_mut(), std::ptr::null());
            if j.is_null() {
                return Err("CreateJobObjectW failed".into());
            }
            let job = Self(j);
            let mut lim: win::Extended = std::mem::zeroed();
            lim.basic.flags = 0x2000 | 0x100 | 0x8;
            lim.basic.active = 4;
            lim.process_mem = 2usize * 1024 * 1024 * 1024;
            if win::SetInformationJobObject(
                j,
                9,
                &mut lim as *mut _ as win::Handle,
                std::mem::size_of_val(&lim) as u32,
            ) == 0
                || win::AssignProcessToJobObject(j, child.as_raw_handle() as win::Handle) == 0
            {
                return Err("could not establish child job limits".into());
            }
            Ok(job)
        }
    }
}
#[cfg(windows)]
impl Drop for Job {
    fn drop(&mut self) {
        unsafe {
            win::CloseHandle(self.0);
        }
    }
}
#[cfg(not(windows))]
pub struct Job;
#[cfg(not(windows))]
impl Job {
    pub fn attach(_: &Child) -> R<Self> {
        Ok(Self)
    }
}

#[cfg(not(windows))]
impl Drop for Job {
    fn drop(&mut self) {}
}

// The experimental preview session keeps no source handle between requests. During a
// request, deny write/delete sharing and verify the same local named identity again
// before publishing a frame. This is not a sandbox and is Windows-only.
#[cfg(windows)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceStamp {
    volume: u32,
    index: u64,
    length: u64,
    created: i64,
    modified: i64,
    changed: i64,
}
#[cfg(windows)]
#[repr(C)]
struct WinFileInfo {
    attributes: u32,
    created: [u32; 2],
    accessed: [u32; 2],
    modified: [u32; 2],
    volume: u32,
    size_high: u32,
    size_low: u32,
    links: u32,
    index_high: u32,
    index_low: u32,
}
#[cfg(windows)]
#[repr(C)]
struct WinBasicInfo {
    created: i64,
    accessed: i64,
    modified: i64,
    changed: i64,
    attributes: u32,
}
#[cfg(windows)]
fn source_stamp(f: &fs::File) -> R<SourceStamp> {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetFileInformationByHandle(h: win::Handle, info: *mut WinFileInfo) -> i32;
        fn GetFileInformationByHandleEx(
            h: win::Handle,
            kind: i32,
            info: *mut std::ffi::c_void,
            len: u32,
        ) -> i32;
    }
    let handle = f.as_raw_handle() as win::Handle;
    let mut info: WinFileInfo = unsafe { std::mem::zeroed() };
    let mut basic: WinBasicInfo = unsafe { std::mem::zeroed() };
    if unsafe { GetFileInformationByHandle(handle, &mut info) } == 0
        || unsafe {
            GetFileInformationByHandleEx(
                handle,
                0,
                (&mut basic as *mut WinBasicInfo).cast(),
                std::mem::size_of::<WinBasicInfo>() as u32,
            )
        } == 0
        || basic.changed <= 0
        || info.attributes & 0x400 != 0
    {
        return Err("no reliable stable source file identity; use a local NTFS copy".into());
    }
    Ok(SourceStamp {
        volume: info.volume,
        index: ((info.index_high as u64) << 32) | info.index_low as u64,
        length: ((info.size_high as u64) << 32) | info.size_low as u64,
        created: basic.created,
        modified: basic.modified,
        changed: basic.changed,
    })
}
#[cfg(windows)]
pub struct SourceGuard {
    file: fs::File,
    stamp: SourceStamp,
}
#[cfg(windows)]
impl SourceGuard {
    pub fn open(path: &Path) -> R<Self> {
        use std::os::windows::fs::OpenOptionsExt;
        let p = local_existing(path, false)?;
        let file = fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(p)
            .map_err(ioerr)?;
        if !file.metadata().map_err(ioerr)?.is_file() {
            return Err("expected regular source".into());
        }
        let stamp = source_stamp(&file)?;
        if stamp.length == 0 || stamp.length > 4_000_000_000 {
            return Err("input length out of range".into());
        }
        Ok(Self { file, stamp })
    }
    pub fn stamp(&self) -> &SourceStamp {
        &self.stamp
    }
    pub fn digest(&mut self) -> R<String> {
        use std::io::{Seek, SeekFrom};
        self.file.seek(SeekFrom::Start(0)).map_err(ioerr)?;
        let mut h = Sha256::new();
        let mut b = [0u8; 131072];
        loop {
            if crate::cancelled() {
                return Err("cancelled".into());
            }
            let n = self.file.read(&mut b).map_err(ioerr)?;
            if n == 0 {
                break;
            }
            h.update(&b[..n]);
        }
        Ok(h.finalize().iter().map(|x| format!("{x:02x}")).collect())
    }
    pub fn verify(&self, path: &Path) -> R<()> {
        let named = Self::open(path)?;
        if self.stamp != source_stamp(&self.file)? || self.stamp != named.stamp {
            return Err("source changed during preview; begin a fresh session".into());
        }
        Ok(())
    }
}

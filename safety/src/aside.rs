//! Makes room for an installer where another program has a file loaded.

use crate::copy::{is_busy, is_program, list_all};
use crate::guard::{hold, is_link, long, wide};
use janitor_core::location::is_inside;
use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE, HANDLE};
use windows::Win32::Security::{
    GetKernelObjectSecurity, SetKernelObjectSecurity, DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR,
};
use windows::Win32::Storage::FileSystem::*;

/// Programs and libraries in these folders that cannot be replaced right now. What lies in the folder of one of
/// the `others` is theirs.
pub fn in_the_way(folders: &[String], others: &[String]) -> Vec<PathBuf> {
    let deeper = |file: &str, folder: &str| others.iter().any(|o| is_inside(file, o) && is_inside(o, folder) && !is_inside(folder, o));
    let files = folders.iter().flat_map(|folder| {
        let items = list_all(Path::new(folder)).map(|l| l.items).unwrap_or_default();
        items.into_iter().filter(|i| !i.folder).map(move |i| (folder, Path::new(folder).join(i.path)))
    });
    files.filter(|(folder, file)| is_program(file) && !deeper(&file.to_string_lossy(), folder) && is_busy(file)).map(|(_, file)| file).collect()
}

/// Moves the file into `away` on the same drive and leaves the same file in its place. Whoever has it loaded goes
/// on with the old one, and nobody holds the new one. If it goes wrong, everything is as it was.
pub fn put_aside(file: &Path, away: &Path) -> io::Result<()> {
    let wrong = |_| io::Error::from(io::ErrorKind::PermissionDenied);
    let (Some(parent), Some(name)) = (file.parent(), file.file_name()) else { return Err(io::ErrorKind::InvalidInput.into()) };
    // Nobody can lead one of the two somewhere else until it is done.
    let (parent, away) = (hold(parent).map_err(wrong)?, hold(away).map_err(wrong)?);
    let place = parent.path().join(name);
    let mut old = OpenOptions::new()
        .access_mode(GENERIC_READ.0 | DELETE.0)
        .share_mode(FILE_SHARE_READ.0)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
        .open(long(&place))?;
    let data = old.metadata()?;
    // One with a second name lies somewhere else too, and may belong to somebody else there.
    if data.is_dir() || is_link(data.file_attributes()) || names(&old)? != 1 {
        return Err(io::ErrorKind::InvalidInput.into());
    }

    let (mut new, copy) = create(away.path())?;
    let result = io::copy(&mut old, &mut new)
        .and_then(|_| new.set_modified(data.modified()?))
        .and_then(|()| same_rights(&old, &new))
        .and_then(|()| rename(&old, &copy.with_extension("old")))
        .and_then(|()| rename(&new, &place).inspect_err(|_| drop(rename(&old, &place))));
    if result.is_err() {
        drop(new);
        let _ = std::fs::remove_file(long(&copy));
    }
    result
}

/// An empty file with a name nobody has there yet.
fn create(folder: &Path) -> io::Result<(File, PathBuf)> {
    for number in 1..10_000 {
        let path = folder.join(format!("{number}.new"));
        if path.with_extension("old").symlink_metadata().is_ok() {
            continue;
        }
        let file = OpenOptions::new()
            .access_mode(GENERIC_WRITE.0 | DELETE.0 | WRITE_DAC.0)
            .share_mode(0)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
            .create_new(true)
            .open(long(&path));
        match file {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            file => return Ok((file?, path)),
        }
    }
    Err(io::ErrorKind::AlreadyExists.into())
}

fn names(file: &File) -> io::Result<u32> {
    let mut about = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: the handle is open, Windows fills the structure.
    unsafe { GetFileInformationByHandle(HANDLE(file.as_raw_handle()), &mut about) }?;
    Ok(about.nNumberOfLinks)
}

/// Who may do what with the one goes for the other too.
fn same_rights(from: &File, to: &File) -> io::Result<()> {
    let (from, to) = (HANDLE(from.as_raw_handle()), HANDLE(to.as_raw_handle()));
    let mut size = 0;
    // SAFETY: the first call returns the size, the second fills a buffer of that size, which lives until the end.
    unsafe {
        let _ = GetKernelObjectSecurity(from, DACL_SECURITY_INFORMATION.0, None, 0, &mut size);
        let mut rights = vec![0u64; (size as usize).div_ceil(8)];
        let descriptor = PSECURITY_DESCRIPTOR(rights.as_mut_ptr().cast());
        GetKernelObjectSecurity(from, DACL_SECURITY_INFORMATION.0, Some(descriptor), size, &mut size)?;
        SetKernelObjectSecurity(to, DACL_SECURITY_INFORMATION, descriptor)?;
    }
    Ok(())
}

/// Moves an open file on its drive, and only this one, whatever lies under its name by now. Replaces nothing.
fn rename(file: &File, to: &Path) -> io::Result<()> {
    let (name, _) = wide(to);
    let name = name.strip_suffix(&[0]).unwrap_or(&name);
    let size = size_of::<FILE_RENAME_INFO>() + size_of_val(name);
    let mut buffer = vec![0u64; size.div_ceil(8)];
    let info: *mut FILE_RENAME_INFO = buffer.as_mut_ptr().cast();
    // SAFETY: the buffer is aligned and has room for the structure and the whole name behind it.
    unsafe {
        (*info).FileNameLength = size_of_val(name) as u32;
        std::ptr::copy_nonoverlapping(name.as_ptr(), (&raw mut (*info).FileName).cast(), name.len());
        SetFileInformationByHandle(HANDLE(file.as_raw_handle()), FileRenameInfo, info.cast(), size as u32)?;
    }
    Ok(())
}

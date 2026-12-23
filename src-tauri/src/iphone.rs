//! What works differently on an iPhone: files (docs/iphone.md). The Swift half is
//! iphone/Sources/VemMail/Files.swift.

use std::ffi::{CString, c_char};
use std::path::{Path, PathBuf};

use tauri::AppHandle;
use vem_core::error::{Code, VemError};

/// The formats an iPhone keeps its photos in. Windows and most mail programs cannot show them.
const IPHONE_PHOTOS: [&str; 2] = ["heic", "heif"];

unsafe extern "C" {
    /// Shows a file full screen inside the app, with Apple's share button.
    fn vem_show_file(path: *const c_char);
    /// Writes a photo again as JPEG, upright. False when it cannot be read or written.
    fn vem_photo_as_jpeg(from: *const c_char, to: *const c_char) -> bool;
}

fn c_path(path: &Path) -> Result<CString, String> {
    CString::new(path.to_str().ok_or("path")?).map_err(|e| e.to_string())
}

fn unreadable(detail: impl Into<String>) -> VemError {
    VemError::new(Code::StoreRead01).with_detail(detail.into())
}

/// "Openen" on an attachment: the iPhone's own viewer, over the message.
pub fn show_file(path: &Path) -> Result<(), String> {
    let path = c_path(path)?;
    // SAFETY: `path` is a valid C string for the whole call; the Swift side copies it before it
    // returns and does its work on the main thread itself.
    unsafe { vem_show_file(path.as_ptr()) };
    Ok(())
}

fn own_folder() -> std::io::Result<PathBuf> {
    let dir = std::env::temp_dir().join("vorige-eeuw-mail").join(uuid::Uuid::new_v4().simple().to_string());
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// A picked file in a folder of its own: the pick screens put every file in one folder, where a
/// second "IMG_0001" takes the place of the first. A photo becomes a JPEG.
pub fn own_copy(picked: &Path) -> Result<PathBuf, VemError> {
    let name = picked.file_name().ok_or_else(|| unreadable("name"))?;
    let dir = own_folder().map_err(|e| unreadable(e.kind().to_string()))?;
    let ext = picked.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    if IPHONE_PHOTOS.contains(&ext.as_str()) {
        let jpeg = dir.join(name).with_extension("jpg");
        let (from, to) = (c_path(picked).map_err(unreadable)?, c_path(&jpeg).map_err(unreadable)?);
        // SAFETY: both are valid C strings for the whole call and the Swift side keeps neither.
        if unsafe { vem_photo_as_jpeg(from.as_ptr(), to.as_ptr()) } {
            return Ok(jpeg);
        }
    }
    let copy = dir.join(name);
    std::fs::copy(picked, &copy).map_err(|e| unreadable(e.kind().to_string()))?;
    Ok(copy)
}

/// Let `write` make a file in the app's own folder, then put its contents in the file the person
/// chose, which only the fs plugin may open.
pub fn write_through<T>(
    app: &AppHandle,
    chosen: &Path,
    write: impl FnOnce(&Path) -> Result<T, VemError>,
) -> Result<T, VemError> {
    use tauri_plugin_fs::FsExt;
    let failed = |e: std::io::Error| VemError::new(Code::StoreWrite01).with_detail(e.kind().to_string());
    let dir = own_folder().map_err(failed)?;
    let own = dir.join("export");
    let result = write(&own).and_then(|done| {
        let mut options = tauri_plugin_fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        let mut target = app.fs().open(chosen.to_path_buf(), options).map_err(failed)?;
        std::io::copy(&mut std::fs::File::open(&own).map_err(failed)?, &mut target).map_err(failed)?;
        Ok(done)
    });
    // Mail does not stay behind in the temporary folder.
    let _ = std::fs::remove_dir_all(&dir);
    result
}

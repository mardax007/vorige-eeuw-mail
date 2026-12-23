//! Old mail that is still on this PC: the usual places, and the places the old programs
//! themselves point at (phase 3 task 2). Only looks; nothing is opened for writing.

use std::path::{Path, PathBuf};

use super::{size_of, source_for};
use crate::model::{ImportKind, ImportSource};
use crate::pcscan::{self, Program};

/// Files Outlook makes itself for calendars and SharePoint; there is no mail in them.
const NOT_MAIL: &[&str] = &["internet calendar subscriptions.pst", "sharepoint lists.pst"];

/// Everything the Import screen offers under "Gevonden op deze computer", each place once.
pub fn find_sources() -> Vec<ImportSource> {
    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    let mut out: Vec<ImportSource> =
        pst_files(&pst_folders(local.as_deref()), pcscan::outlook_files()).iter().filter_map(|p| source_for(p).ok()).collect();
    for (root, program) in pcscan::live_mail_roots() {
        // An empty folder is left behind by many PCs that never used the program.
        if holds_mail(&root, "eml") {
            let label = if program == Program::WindowsMail { "Windows Mail" } else { "Windows Live Mail" };
            out.push(folder_source(ImportKind::Wlm, &root, label));
        }
    }
    for id in local.iter().flat_map(|l| std::fs::read_dir(l.join("Identities")).into_iter().flatten().flatten()) {
        let oe = id.path().join("Microsoft").join("Outlook Express");
        if holds_mail(&oe, "dbx") {
            out.push(folder_source(ImportKind::Dbx, &oe, "Outlook Express"));
        }
    }
    out
}

fn folder_source(kind: ImportKind, path: &Path, label: &str) -> ImportSource {
    ImportSource {
        kind,
        path: path.to_string_lossy().into_owned(),
        size: Some(size_of(path)),
        label: label.into(),
        protected: false,
    }
}

/// Where Outlook puts its files by itself. Documents may have moved (OneDrive, another disk).
fn pst_folders(local: Option<&Path>) -> Vec<PathBuf> {
    let home = std::env::var_os("USERPROFILE").map(PathBuf::from);
    let documents = home.iter().flat_map(|h| ["Documents", "Documenten"].map(|d| h.join(d))).chain(pcscan::registry::documents());
    let in_documents = documents.flat_map(|d| ["Outlook Files", "Outlook-bestanden"].map(|f| d.join(f)));
    local.map(|l| l.join("Microsoft").join("Outlook")).into_iter().chain(in_documents).collect()
}

/// The PST files in these folders plus the ones named by a profile, as far as they still exist.
fn pst_files(folders: &[PathBuf], named: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    let in_folders = folders.iter().flat_map(|d| std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()));
    for path in in_folders.chain(named) {
        let is_pst = path.extension().is_some_and(|x| x.eq_ignore_ascii_case("pst"));
        let name = path.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
        if is_pst && !NOT_MAIL.contains(&name.as_str()) && path.is_file() && !out.iter().any(|p| pcscan::same_path(p, &path)) {
            out.push(path);
        }
    }
    out
}

/// Whether a file with this extension lies in the folder or anywhere below it.
fn holds_mail(dir: &Path, extension: &str) -> bool {
    std::fs::read_dir(dir).into_iter().flatten().flatten().any(|e| {
        let is_dir = e.file_type().is_ok_and(|t| t.is_dir());
        if is_dir { holds_mail(&e.path(), extension) } else { e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case(extension)) }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pst_files_come_once_and_only_when_they_are_there() {
        let dir = tempfile::tempdir().unwrap();
        let elsewhere = tempfile::tempdir().unwrap();
        for name in ["Outlook.pst", "Oud.PST", "SharePoint Lists.pst", "los.txt", "postvak.ost"] {
            std::fs::write(dir.path().join(name), "x").unwrap();
        }
        let moved = elsewhere.path().join("Archief.pst");
        std::fs::write(&moved, "x").unwrap();
        let named = vec![dir.path().join("Outlook.pst"), moved.clone(), elsewhere.path().join("weg.pst")];
        let mut found = pst_files(&[dir.path().to_path_buf(), dir.path().join("bestaat niet")], named);
        found.sort();
        let mut wanted = vec![dir.path().join("Oud.PST"), dir.path().join("Outlook.pst"), moved];
        wanted.sort();
        assert_eq!(found, wanted);
    }

    #[test]
    fn a_folder_without_mail_is_not_offered() {
        let dir = tempfile::tempdir().unwrap();
        let deep = dir.path().join("Solcon").join("Postvak IN");
        std::fs::create_dir_all(&deep).unwrap();
        std::fs::write(dir.path().join("edb.log"), "x").unwrap();
        assert!(!holds_mail(dir.path(), "eml"));
        std::fs::write(deep.join("1.eml"), "x").unwrap();
        assert!(holds_mail(dir.path(), "eml"));
        assert!(!holds_mail(&dir.path().join("weg"), "eml"));
    }
}

//! Where vendors' Windows Bluetooth drivers keep their firmware on this PC,
//! for the loaders that read it from there (Realtek, MediaTek, Qualcomm).
//!
//! A driver package sits in the driver store
//! (System32\DriverStore\FileRepository\<inf>_<arch>_<hash>), and its install
//! may copy files into the Windows folder, System32 or System32\drivers,
//! sometimes under another name. The copies stay after the adapter moved to
//! WinUSB, and those outside the driver store may stay after the package
//! itself was removed (issue #86). Callers check the content themselves.

use std::path::{Path, PathBuf};

/// The file names to look for
pub(crate) enum Names<'a> {
    /// These names (Windows ignores their case)
    Exact(&'a [String]),
    /// Every file whose lower-case name passes this test
    Matching(&'a dyn Fn(&str) -> bool),
}

/// The driver's files on this PC, newest first: in the driver store's
/// packages whose lower-case folder name passes `package`, and in the
/// Windows folder, System32, System32\drivers and `extra`
pub(crate) fn find(windows: &Path, names: Names, package: &dyn Fn(&str) -> bool, extra: &[PathBuf]) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = Vec::new();
    let store = windows.join("System32").join("DriverStore").join("FileRepository");
    if let Ok(entries) = std::fs::read_dir(store) {
        for e in entries.flatten() {
            if package(&e.file_name().to_string_lossy().to_ascii_lowercase()) {
                found.extend(in_folder(&e.path(), &names));
            }
        }
    }
    let folders =
        [windows.to_path_buf(), windows.join("System32"), windows.join("System32").join("drivers")].into_iter();
    for folder in folders.chain(extra.iter().cloned()) {
        found.extend(in_folder(&folder, &names));
    }
    found.sort();
    found.dedup();
    let modified = |p: &PathBuf| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    found.sort_by_key(|p| std::cmp::Reverse(modified(p)));
    found
}

fn in_folder(folder: &Path, names: &Names) -> Vec<PathBuf> {
    match names {
        Names::Exact(list) => list.iter().map(|n| folder.join(n)).filter(|p| p.is_file()).collect(),
        Names::Matching(test) => std::fs::read_dir(folder)
            .map(|entries| {
                entries
                    .flatten()
                    .filter(|e| test(&e.file_name().to_string_lossy().to_ascii_lowercase()))
                    .map(|e| e.path())
                    .filter(|p| p.is_file())
                    .collect()
            })
            .unwrap_or_default(),
    }
}

/// Any package of the driver store (OEM packages name their INF differently)
pub(crate) fn any_package(_: &str) -> bool {
    true
}

/// The file name of a path, for the log (a folder may hold the user's name)
pub(crate) fn file_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// The version of the driver store package a driver file sits in, from
/// the `DriverVer=` line of its INF's [Version] section ("26.40.3.69");
/// None for a copy outside the driver store or an INF without one
pub fn package_version(file: &Path) -> Option<String> {
    let package = file.parent()?;
    let store = package.parent()?;
    if !store.file_name().is_some_and(|n| n.eq_ignore_ascii_case("FileRepository")) {
        return None;
    }
    let mut infs: Vec<PathBuf> = std::fs::read_dir(package)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("inf")))
        .collect();
    infs.sort();
    infs.iter().find_map(|p| std::fs::read(p).ok().and_then(|data| inf_driver_version(&inf_text(&data))))
}

/// An INF's text: UTF-16 with its byte order mark, else UTF-8 or ANSI
/// (whose non-ASCII characters do not matter here)
fn inf_text(data: &[u8]) -> String {
    let utf16 = |bytes: &[u8], le: bool| {
        let units: Vec<u16> = bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&c| if le { u16::from_le_bytes(c) } else { u16::from_be_bytes(c) })
            .collect();
        String::from_utf16_lossy(&units)
    };
    match data {
        [0xFF, 0xFE, rest @ ..] => utf16(rest, true),
        [0xFE, 0xFF, rest @ ..] => utf16(rest, false),
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        _ => String::from_utf8_lossy(data).into_owned(),
    }
}

/// The version of `DriverVer = mm/dd/yyyy,w.x.y.z` in the [Version]
/// section of an INF's text; None without one or with a %token%
fn inf_driver_version(text: &str) -> Option<String> {
    let mut in_version = false;
    for line in text.lines() {
        let line = line.split(';').next().unwrap_or("").trim();
        if let Some(section) = line.strip_prefix('[') {
            in_version = section.trim_end_matches(']').trim().eq_ignore_ascii_case("Version");
            continue;
        }
        if !in_version {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else { continue };
        if !key.trim().eq_ignore_ascii_case("DriverVer") {
            continue;
        }
        let version = value.split_once(',')?.1.trim().trim_matches('"').trim();
        let valid = !version.is_empty()
            && version.split('.').count() <= 4
            && version.split('.').all(|p| !p.is_empty() && p.len() <= 5 && p.bytes().all(|b| b.is_ascii_digit()));
        return valid.then(|| version.to_owned());
    }
    None
}

/// What the last firmware loader read ([`loaded_firmware`])
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LoadedFirmware {
    /// The files it read from the vendor's Windows driver, in order
    /// ("BT_RAM_CODE_MT7925_1_1_hdr.bin")
    pub driver_files: Vec<String>,
    /// The version of the driver package the first of them came from
    /// ([`package_version`])
    pub driver_version: Option<String>,
    /// It read a file from the firmware folder
    pub folder: bool,
}

static LOADED: std::sync::Mutex<Option<LoadedFirmware>> = std::sync::Mutex::new(None);

fn update_loaded(f: impl FnOnce(&mut LoadedFirmware)) {
    let mut loaded = LOADED.lock().unwrap_or_else(|e| e.into_inner());
    f(loaded.get_or_insert_with(LoadedFirmware::default));
}

/// What the firmware loader of the stack started last read, from the
/// vendor's Windows driver or the firmware folder
pub fn loaded_firmware() -> LoadedFirmware {
    LOADED.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_default()
}

/// Forgets what an earlier stack's loader read
pub(crate) fn reset_loaded() {
    *LOADED.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// A loader read `name` from the vendor's Windows driver, at `path` (in a
/// container there, for MediaTek)
pub(crate) fn note_driver_file(name: &str, path: &Path) {
    let version = package_version(path);
    tracing::debug!("firmware: {name} from the driver, package version {version:?}");
    update_loaded(|l| {
        if !l.driver_files.iter().any(|f| f.eq_ignore_ascii_case(name)) {
            l.driver_files.push(name.to_owned());
        }
        if l.driver_version.is_none() {
            l.driver_version = version;
        }
    });
}

/// A loader read a file from the firmware folder
pub(crate) fn note_folder_file() {
    update_loaded(|l| l.folder = true);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_store_the_windows_folders_and_extra_folders_are_searched() {
        let windows = std::env::temp_dir().join(format!("bc-driver-files-{}", std::process::id()));
        let package = windows.join("System32").join("DriverStore").join("FileRepository").join("vendor.inf_amd64_1");
        let other = windows.join("System32").join("DriverStore").join("FileRepository").join("other.inf_amd64_2");
        let drivers = windows.join("System32").join("drivers");
        let extra = windows.join("Extra");
        for d in [&package, &other, &drivers, &extra] {
            std::fs::create_dir_all(d).unwrap();
        }
        for p in [
            package.join("fw.dat"),
            other.join("fw.dat"),
            windows.join("fw"),
            drivers.join("fw.dat"),
            extra.join("FW.DAT"),
        ] {
            std::fs::write(p, b"x").unwrap();
        }
        let names = ["fw.dat".to_string(), "fw".to_string()];
        let only_vendor = |n: &str| n.starts_with("vendor.inf");
        let exact = find(&windows, Names::Exact(&names), &only_vendor, std::slice::from_ref(&extra));
        let matching =
            find(&windows, Names::Matching(&|n: &str| n.starts_with("fw")), &any_package, std::slice::from_ref(&extra));
        let _ = std::fs::remove_dir_all(&windows);
        // The other package is left out; the extra folder's file matches
        // whatever its case
        assert_eq!(exact.len(), 4, "{exact:?}");
        assert!(exact.iter().all(|p| !p.starts_with(&other)));
        assert_eq!(matching.len(), 5, "{matching:?}");
    }

    #[test]
    fn driver_ver_is_read_from_the_version_section() {
        let inf = "; a comment\r\n[Version]\r\nSignature=\"$WINDOWS NT$\"\r\nClass = Bluetooth\r\n\
                   DriverVer = 08/21/2025, 26.40.3.69 ; build\r\n\r\n[Strings]\r\nDriverVer=01/01/2000,1.0\r\n";
        assert_eq!(inf_driver_version(inf).as_deref(), Some("26.40.3.69"));
        // Any case, no spaces
        assert_eq!(inf_driver_version("[version]\ndriverver=1/2/2024,1.2.3.4").as_deref(), Some("1.2.3.4"));
        // Only [Version] counts
        assert_eq!(inf_driver_version("[Strings]\nDriverVer=01/01/2000,1.0\n"), None);
        // A %token% or no version after the date
        assert_eq!(inf_driver_version("[Version]\nDriverVer=%Date%,%Ver%\n"), None);
        assert_eq!(inf_driver_version("[Version]\nDriverVer=08/21/2025\n"), None);
        assert_eq!(inf_driver_version(""), None);
    }

    #[test]
    fn inf_text_reads_utf16_and_utf8() {
        let text = "[Version]\r\nDriverVer=08/21/2025,1.0.0.5\r\n";
        let mut le = vec![0xFF, 0xFE];
        le.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
        let mut be = vec![0xFE, 0xFF];
        be.extend(text.encode_utf16().flat_map(u16::to_be_bytes));
        let mut bom = vec![0xEF, 0xBB, 0xBF];
        bom.extend(text.as_bytes());
        for data in [le, be, bom, text.as_bytes().to_vec()] {
            assert_eq!(inf_driver_version(&inf_text(&data)).as_deref(), Some("1.0.0.5"));
        }
    }

    #[test]
    fn package_version_needs_the_driver_store() {
        let root = std::env::temp_dir().join(format!("bc-driver-ver-{}", std::process::id()));
        let package = root.join("FileRepository").join("vendor.inf_amd64_1");
        let other = root.join("drivers");
        for d in [&package, &other] {
            std::fs::create_dir_all(d).unwrap();
        }
        let inf = "[Version]\r\nDriverVer=08/21/2025,3.1.0.2\r\n";
        std::fs::write(package.join("vendor.inf"), inf).unwrap();
        std::fs::write(package.join("fw.dat"), b"x").unwrap();
        std::fs::write(other.join("vendor.inf"), inf).unwrap();
        std::fs::write(other.join("fw.dat"), b"x").unwrap();
        let in_store = package_version(&package.join("fw.dat"));
        let outside = package_version(&other.join("fw.dat"));
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(in_store.as_deref(), Some("3.1.0.2"));
        assert_eq!(outside, None);
    }
}

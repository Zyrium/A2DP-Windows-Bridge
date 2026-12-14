//! PC audio link: this installation's id and the long-term key of each PC
//! it is paired with, in `pairing\pc_link_keys.txt` (crate::paths),
//! encrypted for the Windows user (win_sys::dpapi; the service's account in
//! service mode). Never in settings.json, IPC, the logs or a bundle: the
//! settings keep only the list the user sees (`PcLinkSettings::paired`).
//!
//! The file's text: `id <32 hex digits>` once, then `key <32 hex digits>
//! <64 hex digits>` per paired PC (its install id, the key). Only an
//! encrypted file is taken (no plain-text file of an older version can
//! exist). A file that reads but cannot be decrypted, or is not ours,
//! counts as none: its pairings are gone (the PCs pair again; a file that
//! does not decrypt is kept as `.undecryptable`), and a new id is made when
//! one is needed. Lines that do not parse are dropped. A file that cannot
//! be read at all (in use, no access) is not taken as none: the store is
//! [`KeyStore::unreadable`] and changes nothing on disk until it can be read.

use std::io;
use std::path::{Path, PathBuf};

use lan_audio::PeerId;
use lan_audio::wire::KEY_LEN;
use zeroize::{Zeroize, Zeroizing};

/// The keys at rest
pub struct KeyStore {
    path: PathBuf,
    /// None until one is needed (no file is written before)
    id: Option<PeerId>,
    keys: Vec<(PeerId, Zeroizing<[u8; KEY_LEN]>)>,
    /// The file is there but could not be read: nothing is known, nothing
    /// is written
    unreadable: bool,
}

impl std::fmt::Debug for KeyStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KeyStore")
            .field("has_id", &self.id.is_some())
            .field("keys", &self.keys.len())
            .field("unreadable", &self.unreadable)
            .finish()
    }
}

/// The file's plain text: Ok(None) when there is none, or none that counts
/// (not encrypted, or not for this Windows user: set aside); Err when it
/// cannot be read now
fn read(path: &Path) -> io::Result<Option<Zeroizing<Vec<u8>>>> {
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let Some(blob) = bytes.strip_prefix(win_sys::dpapi::MAGIC.as_slice()) else {
        tracing::warn!("PC audio link: the paired PCs' file is not encrypted, none kept");
        return Ok(None);
    };
    match win_sys::dpapi::unprotect(blob) {
        Ok(text) => Ok(Some(Zeroizing::new(text))),
        Err(_) => {
            let mut aside = path.as_os_str().to_owned();
            aside.push(".undecryptable");
            let moved = std::fs::rename(path, PathBuf::from(aside)).is_ok();
            tracing::warn!(moved, "PC audio link: the paired PCs' file cannot be decrypted here, none kept");
            Ok(None)
        }
    }
}

fn parse_key(text: &str) -> Option<Zeroizing<[u8; KEY_LEN]>> {
    let text = text.as_bytes();
    if text.len() != 2 * KEY_LEN {
        return None;
    }
    let mut key = Zeroizing::new([0u8; KEY_LEN]);
    let digit = |c: u8| (c as char).to_digit(16).map(|d| d as u8);
    for (out, pair) in key.iter_mut().zip(text.as_chunks::<2>().0) {
        *out = digit(pair[0])? << 4 | digit(pair[1])?;
    }
    Some(key)
}

impl KeyStore {
    /// No id, no keys, kept nowhere (a link without a settings folder)
    pub fn empty() -> KeyStore {
        KeyStore { path: PathBuf::new(), id: None, keys: Vec::new(), unreadable: false }
    }

    /// The file `path` as it is on disk; nothing there (or nothing usable):
    /// empty; not readable now: [`KeyStore::unreadable`]
    pub fn load(path: &Path) -> KeyStore {
        KeyStore::load_with(path, read)
    }

    /// [`KeyStore::load`] with `read` in place of reading the file (the
    /// tests' failing reads)
    pub(crate) fn load_with(path: &Path, read: impl Fn(&Path) -> io::Result<Option<Zeroizing<Vec<u8>>>>) -> KeyStore {
        let mut store = KeyStore { path: path.to_path_buf(), id: None, keys: Vec::new(), unreadable: false };
        let bytes = match read(path) {
            Ok(Some(b)) => b,
            Ok(None) => return store,
            Err(e) => {
                tracing::warn!("PC audio link: the paired PCs cannot be read now ({}), the link waits", e.kind());
                store.unreadable = true;
                return store;
            }
        };
        let Ok(text) = std::str::from_utf8(&bytes) else {
            tracing::warn!("PC audio link: the paired PCs' file is not text, none kept");
            return store;
        };
        let mut dropped = 0usize;
        for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
            let mut words = line.split_ascii_whitespace();
            match (words.next(), words.next(), words.next(), words.next()) {
                (Some("id"), Some(id), None, None) if store.id.is_none() => match lan_audio::id_from_hex(id) {
                    Some(id) => store.id = Some(id),
                    None => dropped += 1,
                },
                (Some("key"), Some(id), Some(key), None) => match (lan_audio::id_from_hex(id), parse_key(key)) {
                    (Some(id), Some(key)) if !store.keys.iter().any(|(k, _)| *k == id) => store.keys.push((id, key)),
                    _ => dropped += 1,
                },
                _ => dropped += 1,
            }
        }
        if dropped > 0 {
            tracing::warn!(dropped, "PC audio link: lines of the paired PCs' file dropped");
        }
        store
    }

    /// The file could not be read: what it holds is not known
    pub fn unreadable(&self) -> bool {
        self.unreadable
    }

    /// Where it is kept
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// This installation's id: made once and kept (one that cannot be saved
    /// lasts until the core ends). None while the file cannot be read: the
    /// id in it is not known, and a new one would replace it.
    pub fn id(&mut self) -> Option<PeerId> {
        if self.unreadable {
            return None;
        }
        if let Some(id) = self.id {
            return Some(id);
        }
        let id = lan_audio::new_install_id();
        self.id = Some(id);
        match self.save() {
            Ok(()) => tracing::info!("PC audio link: this installation's id made"),
            Err(e) => tracing::warn!("PC audio link: this installation's id cannot be saved ({})", e.kind()),
        }
        Some(id)
    }

    /// The key shared with the PC `id`
    pub fn key(&self, id: &PeerId) -> Option<[u8; KEY_LEN]> {
        self.keys.iter().find(|(k, _)| k == id).map(|(_, key)| **key)
    }

    /// The install ids that have a key, oldest first
    pub fn ids(&self) -> Vec<PeerId> {
        self.keys.iter().map(|(id, _)| *id).collect()
    }

    /// Keeps `key` for the PC `id` (replacing an older one) and saves
    pub fn insert(&mut self, id: PeerId, key: &[u8; KEY_LEN]) -> io::Result<()> {
        self.keys.retain(|(k, _)| *k != id);
        self.keys.push((id, Zeroizing::new(*key)));
        self.save()
    }

    /// Forgets the PC `id`'s key and saves; false: there was none
    pub fn remove(&mut self, id: &PeerId) -> io::Result<bool> {
        let before = self.keys.len();
        self.keys.retain(|(k, _)| k != id);
        if self.keys.len() == before {
            return Ok(false);
        }
        self.save().map(|()| true)
    }

    /// Brings the settings' list and the keys together: a listed PC
    /// without a key (or with an id that does not parse, or listed twice)
    /// leaves the list, a key without a listed PC is deleted. True when
    /// `paired` changed (the settings are to be saved).
    /// Changes nothing while the file cannot be read.
    pub fn reconcile(&mut self, paired: &mut Vec<ipc::PcLinkPaired>) -> bool {
        if self.unreadable {
            return false;
        }
        let before = paired.len();
        let mut seen: Vec<PeerId> = Vec::new();
        paired.retain(|p| match lan_audio::id_from_hex(&p.id) {
            Some(id) if self.key(&id).is_some() && !seen.contains(&id) => {
                seen.push(id);
                true
            }
            _ => false,
        });
        // The listed ids in their usual spelling
        let mut respelled = false;
        for p in paired.iter_mut() {
            if let Some(id) = lan_audio::id_from_hex(&p.id)
                && p.id != lan_audio::id_to_hex(&id)
            {
                p.id = lan_audio::id_to_hex(&id);
                respelled = true;
            }
        }
        let keys = self.keys.len();
        self.keys.retain(|(id, _)| seen.contains(id));
        let unlisted = keys - self.keys.len();
        if unlisted > 0
            && let Err(e) = self.save()
        {
            tracing::warn!("PC audio link: the paired PCs cannot be saved ({})", e.kind());
        }
        let dropped = before - paired.len();
        if dropped > 0 || unlisted > 0 {
            tracing::info!(dropped, unlisted, "PC audio link: paired PCs without a key, keys without a PC removed");
        }
        dropped > 0 || respelled
    }

    fn save(&self) -> io::Result<()> {
        use std::fmt::Write;
        if self.unreadable {
            return Err(io::Error::other("the paired PCs' file could not be read"));
        }
        let mut text = Zeroizing::new(String::new());
        if let Some(id) = &self.id {
            let _ = writeln!(text, "id {}", lan_audio::id_to_hex(id));
        }
        for (id, key) in &self.keys {
            let mut hex = String::with_capacity(2 * KEY_LEN);
            for b in key.iter() {
                let _ = write!(hex, "{b:02x}");
            }
            let _ = writeln!(text, "key {} {hex}", lan_audio::id_to_hex(id));
            hex.zeroize();
        }
        win_sys::dpapi::write_secret(&self.path, text.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("bluecaster-pc-link-keys-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn listed(id: &PeerId, name: &str) -> ipc::PcLinkPaired {
        ipc::PcLinkPaired { id: lan_audio::id_to_hex(id), name: name.into() }
    }

    #[test]
    fn the_id_and_keys_go_to_disk_encrypted_and_back() {
        let d = dir("roundtrip");
        let path = d.join("pairing").join("pc_link_keys.txt");
        let mut s = KeyStore::load(&path);
        assert!(!path.exists(), "nothing written before it is needed");
        let id = s.id().unwrap();
        s.insert([1; 16], &[0xAB; 32]).unwrap();
        s.insert([2; 16], &[0xCD; 32]).unwrap();
        s.insert([1; 16], &[0xEF; 32]).unwrap();
        let on_disk = std::fs::read(&path).unwrap();
        assert!(win_sys::dpapi::is_encrypted(&on_disk));
        let hex = lan_audio::id_to_hex(&id);
        assert!(!on_disk.windows(hex.len()).any(|w| w == hex.as_bytes()), "plain text on disk");
        let mut again = KeyStore::load(&path);
        assert_eq!(again.id(), Some(id), "the id is kept");
        assert_eq!(again.key(&[1; 16]), Some([0xEF; 32]));
        assert_eq!(again.key(&[2; 16]), Some([0xCD; 32]));
        assert_eq!(again.ids(), [[2; 16], [1; 16]], "oldest first, a new pairing last");
        assert!(again.remove(&[2; 16]).unwrap());
        assert!(!again.remove(&[2; 16]).unwrap());
        assert_eq!(KeyStore::load(&path).ids(), [[1; 16]]);
        assert!(!format!("{again:?}").contains("239"), "no key in Debug");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_foreign_or_garbled_file_counts_as_none() {
        let d = dir("foreign");
        let path = d.join("pc_link_keys.txt");
        std::fs::create_dir_all(&d).unwrap();
        // Encrypted by someone else (not decryptable here): set aside
        let mut foreign = win_sys::dpapi::MAGIC.to_vec();
        foreign.extend_from_slice(&[0x55; 200]);
        std::fs::write(&path, &foreign).unwrap();
        let mut s = KeyStore::load(&path);
        assert!(s.ids().is_empty());
        assert!(d.join("pc_link_keys.txt.undecryptable").exists());
        // A new id is made when needed
        s.id();
        // Lines that do not parse are dropped, the rest kept
        let text = format!(
            "id nothex\nid {}\nkey {} {}\nkey 1234 {}\nkey {} short\nwhat ever\n",
            lan_audio::id_to_hex(&[7; 16]),
            lan_audio::id_to_hex(&[3; 16]),
            "11".repeat(32),
            "22".repeat(32),
            lan_audio::id_to_hex(&[4; 16]),
        );
        win_sys::dpapi::write_secret(&path, text.as_bytes()).unwrap();
        let mut s = KeyStore::load(&path);
        assert_eq!(s.ids(), [[3; 16]]);
        assert_eq!(s.id(), Some([7; 16]));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_list_and_the_keys_are_brought_together() {
        let d = dir("reconcile");
        let path = d.join("pc_link_keys.txt");
        let mut s = KeyStore::load(&path);
        s.insert([1; 16], &[1; 32]).unwrap();
        s.insert([2; 16], &[2; 32]).unwrap();
        // 1 listed (in capitals, twice), 3 listed without a key, 2 a key
        // without a listing, one id that does not parse
        let mut paired = vec![
            ipc::PcLinkPaired { id: lan_audio::id_to_hex(&[0xAA; 16]).to_uppercase(), name: "x".into() },
            listed(&[1; 16], "Desk"),
            listed(&[1; 16], "Desk again"),
            listed(&[3; 16], "Gone"),
            ipc::PcLinkPaired { id: "nonsense".into(), name: "?".into() },
        ];
        paired[1].id = paired[1].id.to_uppercase();
        assert!(s.reconcile(&mut paired));
        assert_eq!(paired, [listed(&[1; 16], "Desk")]);
        assert_eq!(s.ids(), [[1; 16]]);
        assert_eq!(KeyStore::load(&path).ids(), [[1; 16]], "the unlisted key is deleted on disk");
        // Consistent: nothing changes
        assert!(!s.reconcile(&mut paired));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_plain_text_file_is_not_taken() {
        let d = dir("plain");
        let path = d.join("pc_link_keys.txt");
        std::fs::create_dir_all(&d).unwrap();
        let text = format!("id {}\nkey {} {}\n", "07".repeat(16), "03".repeat(16), "11".repeat(32));
        std::fs::write(&path, &text).unwrap();
        let s = KeyStore::load(&path);
        assert!(s.ids().is_empty() && !s.unreadable());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_file_that_cannot_be_read_now_changes_nothing() {
        let d = dir("unreadable");
        let path = d.join("pc_link_keys.txt");
        let mut good = KeyStore::load(&path);
        let id = good.id().unwrap();
        good.insert([1; 16], &[1; 32]).unwrap();
        let on_disk = std::fs::read(&path).unwrap();
        // A read that fails (another process holds the file)
        let busy = |_: &Path| -> io::Result<Option<Zeroizing<Vec<u8>>>> { Err(io::Error::from_raw_os_error(32)) };
        let mut s = KeyStore::load_with(&path, busy);
        assert!(s.unreadable());
        let mut paired = vec![listed(&[1; 16], "Desk"), listed(&[2; 16], "Other")];
        assert!(!s.reconcile(&mut paired), "nothing dropped");
        assert_eq!(paired.len(), 2);
        assert_eq!(s.id(), None, "no new id");
        assert!(s.insert([3; 16], &[3; 32]).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), on_disk, "the file is untouched");
        // Readable again: as it was
        let mut again = KeyStore::load(&path);
        assert_eq!((again.id(), again.key(&[1; 16])), (Some(id), Some([1; 32])));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_file_held_open_by_another_process_is_unreadable_not_gone() {
        use std::os::windows::fs::OpenOptionsExt;
        let d = dir("held");
        let path = d.join("pc_link_keys.txt");
        KeyStore::load(&path).insert([1; 16], &[1; 32]).unwrap();
        // No sharing at all: the read fails as a sharing violation
        let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(&path).unwrap();
        let s = KeyStore::load(&path);
        assert!(s.unreadable());
        drop(held);
        assert_eq!(KeyStore::load(&path).ids(), [[1; 16]]);
        let _ = std::fs::remove_dir_all(&d);
    }
}

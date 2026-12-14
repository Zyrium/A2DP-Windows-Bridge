//! PC audio link (developer mode): one PC sends what it plays to another PC
//! over the local network (crate lan-audio), and that PC plays it through
//! its headphones. The PCs pair once: the receiving PC shows a 6-digit
//! code, the sending PC types it.
//!
//! One thread, "pc-link", per run (a role with its address, port and
//! pairing; changes of those start a new run, the microphone settings and
//! the receiving PC's list of paired PCs are taken by the running one):
//!
//! - send: finds the paired PC `send_to` on the network (or takes the
//!   typed address), starts the [`lan_audio::Sender`] and feeds it the
//!   capture of this PC's default output (System Loopback; the test tone
//!   from the command line). The capture is opened again when it ends or
//!   the default output changes, and tried again every 2 s while it cannot
//!   be opened. A receiving PC that stops answering is looked for again
//!   (it may have a new address). The receiving PC's headset microphone,
//!   asked for while the setting is on (and, for a virtual cable, while an
//!   app records from it), plays on the output the settings name through a
//!   render channel opened the way the receive side opens its own. No
//!   Bluetooth: it runs without an adapter and without a stream.
//! - receive: listens with a [`lan_audio::Receiver`] for the paired PCs.
//!   Each sender's audio plays on Windows' default output through a render
//!   channel of its own (session-host: in the session agent when the core
//!   runs as a service, with the renderer's prefill as the playout buffer
//!   and its drift control following the sender's clock), so it mixes with
//!   this PC's own sound and any stream's capture takes it. While a
//!   stream's source is the PC audio link (`audio_capture::received`,
//!   [`Origin::PcLink`]), the first sender's audio goes to that stream
//!   instead, and its render channel is closed meanwhile (as the A2DP sink
//!   tool does). Pairing opens on it ([`PcLink::pairing_open`]); a PC that
//!   pairs is stored. The headset microphone goes to the senders that ask
//!   for it through [`RemoteMic`], which the microphone paths feed.
//!
//! The pairings are kept by the [`Owner`] (the settings' list) and in
//! [`KeyStore`] (the keys). The state goes out about once a second, and on
//! changes, as [`ServiceEvent::PcLink`].

use std::net::{SocketAddr, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use audio_capture::received::Origin;
use audio_capture::{Capture, CaptureOptions, Format, Running, SampleFormat, Sink, Source};
use lan_audio::wire::{FRAME_BYTES, MAX_FRAMES};
use lan_audio::{
    MAX_PEERS, MicFeed, MicHandler, PairError, PairingClosed, PairingEvent, PeerHandler, PeerId, PeerInfo, Receiver,
    SenderConfig, SenderStats,
};
use session_host::host::render::{RenderChannel, RenderTarget};

use crate::pc_link_keys::KeyStore;
use crate::service::ServiceEvent;
use crate::settings::Settings;

/// The playout buffer of each sender's render channel (and of the
/// microphone's on the sending PC): packets of 5 ms arrive evenly on a
/// local network, so less than the A2DP sink tool's 150 ms
pub const PREFILL_MS: u32 = 60;
/// The capture's rate on the sending PC (Windows converts)
const CAPTURE_RATE: u32 = 48_000;
const REPORT_EVERY: Duration = Duration::from_secs(1);
/// Binding, resolving, the socket and the capture: tried again this often
const RETRY_EVERY: Duration = Duration::from_secs(2);
/// A render channel that did not open, or was lost: tried again after this
const REOPEN_EVERY: Duration = Duration::from_secs(1);
/// The run's thread wakes at least this often
const TICK: Duration = Duration::from_millis(50);
/// A render channel's close: not waited on long
const CLOSE_WAIT: Duration = Duration::from_millis(200);
/// How long one look for the paired PC on the network lasts
const FIND_TIMEOUT: Duration = Duration::from_secs(3);
/// The paired PC is looked for again no sooner than this after the last
/// look started
const FIND_EVERY: Duration = Duration::from_secs(5);
/// No answer of the receiving PC for this long: it is looked for again
const SILENT_FOR: Duration = Duration::from_secs(4);
/// pc_link.pair: the exchange itself (the whole call answers within 15 s)
const PAIR_TIMEOUT: Duration = Duration::from_secs(8);
/// pc_link.scan: how long a typed address is asked
const PROBE_TIMEOUT: Duration = Duration::from_millis(1500);

/// What a run does
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Config {
    /// This PC (`me`) sends its audio to the receiving PC of `pairing`
    /// (None: not paired, nothing is sent): at `host` (an address or a
    /// name; empty: found on the network) and `port`
    Send {
        host: String,
        port: u16,
        source: SendSource,
        me: lan_audio::Identity,
        pairing: Option<lan_audio::Pairing>,
        mic: MicConfig,
    },
    /// Other PCs' audio, on UDP `port` (0: any free port, for tests): of
    /// the PCs in `pairings` only
    Receive { port: u16, me: lan_audio::Identity, pairings: Vec<lan_audio::Pairing> },
    /// The role `role` waits: the paired PCs' file cannot be read now (this
    /// PC's id and keys are not known); tried again when the link is
    /// applied next
    Waiting { role: &'static str },
}

/// send: the receiving PC's headset microphone on this PC
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MicConfig {
    pub on: bool,
    /// A Windows output's id ("" the default output)
    pub output: String,
    /// `output` is the path of a WAV file to write instead: the command
    /// line's test switch only, never from the settings
    pub file: bool,
}

/// The command line's test pairing (--pc-link-key): both cores take these
/// install ids and the key given on both command lines, so that two cores
/// link without pairing (the tests, the emulator)
pub const TEST_SENDER_ID: lan_audio::PeerId = *b"bc-test-sender\0\0";
pub const TEST_RECEIVER_ID: lan_audio::PeerId = *b"bc-test-receiver";

/// The sending side of the test pairing: this PC and its receiving PC
pub fn test_send(key: [u8; 32]) -> (lan_audio::Identity, lan_audio::Pairing) {
    let me = lan_audio::Identity { id: TEST_SENDER_ID, name: computer_name() };
    (me, lan_audio::Pairing { peer_id: TEST_RECEIVER_ID, name: String::new(), key })
}

/// The receiving side of the test pairing: this PC and its sending PC
pub fn test_receive(key: [u8; 32]) -> (lan_audio::Identity, Vec<lan_audio::Pairing>) {
    let me = lan_audio::Identity { id: TEST_RECEIVER_ID, name: computer_name() };
    (me, vec![lan_audio::Pairing { peer_id: TEST_SENDER_ID, name: String::new(), key }])
}

/// What the sending PC sends
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SendSource {
    /// Its default output (System Loopback)
    Loopback,
    /// The test tone (the command line, the tests)
    TestTone,
}

impl Config {
    /// The run the settings ask for, with this PC's identity `me` and the
    /// keys of `keys`; None while the link is off. The listed PCs without
    /// a key are left out.
    pub fn from_settings(s: &Settings, me: lan_audio::Identity, keys: &KeyStore) -> Option<Config> {
        let paired = |p: &ipc::PcLinkPaired| {
            let id = lan_audio::id_from_hex(&p.id)?;
            Some(lan_audio::Pairing { peer_id: id, name: p.name.clone(), key: keys.key(&id)? })
        };
        match s.pc_link()? {
            "send" => Some(Config::Send {
                host: s.pc_link.host.trim().to_string(),
                port: s.pc_link.port,
                source: SendSource::Loopback,
                me,
                pairing: lan_audio::id_from_hex(&s.pc_link.send_to)
                    .and_then(|to| s.pc_link.paired.iter().find(|p| lan_audio::id_from_hex(&p.id) == Some(to)))
                    .and_then(paired),
                // Never a file from the settings: a client must not make
                // the core write where it likes
                mic: MicConfig { on: s.pc_link.mic, output: s.pc_link.mic_output.trim().to_string(), file: false },
            }),
            "receive" => Some(Config::Receive {
                port: s.pc_link.port,
                me,
                pairings: s.pc_link.paired.iter().filter_map(paired).collect(),
            }),
            _ => None,
        }
    }

    fn role(&self) -> &'static str {
        match self {
            Config::Send { .. } => "send",
            Config::Receive { .. } => "receive",
            Config::Waiting { role } => role,
        }
    }

    /// Whether going from `self` to `next` needs a new run: another role,
    /// address, port, identity or pairing. The microphone (send) and the
    /// list of paired PCs (receive) are taken by the running one.
    pub fn restarts(&self, next: &Config) -> bool {
        match (self, next) {
            (
                Config::Send { host, port, source, me, pairing, mic: _ },
                Config::Send { host: h, port: p, source: s, me: m, pairing: pa, mic: _ },
            ) => host != h || port != p || source != s || me != m || pairing != pa,
            (Config::Receive { port, me, pairings: _ }, Config::Receive { port: p, me: m, pairings: _ }) => {
                port != p || me != m
            }
            (Config::Waiting { role }, Config::Waiting { role: r }) => role != r,
            _ => true,
        }
    }
}

/// Keeps the settings' list of paired PCs (PcLinkSettings::paired): the
/// service (its settings), a settings file (the command line, the tests)
pub trait Owner: Send + Sync {
    /// The settings' PC audio link part as it is now
    fn link_settings(&self) -> ipc::PcLinkSettings;
    /// Changes it with `change`, saves the settings and runs the link as
    /// they say now. May wait for the settings: never called on a run's
    /// own thread.
    fn update(&self, change: &mut dyn FnMut(&mut ipc::PcLinkSettings));
}

/// An [`Owner`] that is a settings.json on disk: read for each question,
/// written for each change; `after` runs the link as the new settings say
pub struct FileOwner {
    dir: PathBuf,
    after: Box<dyn Fn(&Settings) + Send + Sync>,
    lock: Mutex<()>,
}

impl FileOwner {
    pub fn new(dir: &Path, after: impl Fn(&Settings) + Send + Sync + 'static) -> FileOwner {
        FileOwner { dir: dir.to_path_buf(), after: Box::new(after), lock: Mutex::new(()) }
    }
}

impl Owner for FileOwner {
    fn link_settings(&self) -> ipc::PcLinkSettings {
        Settings::load(&self.dir).pc_link
    }

    fn update(&self, change: &mut dyn FnMut(&mut ipc::PcLinkSettings)) {
        let s = {
            let _one = self.lock.lock().unwrap_or_else(|e| e.into_inner());
            let mut s = Settings::load(&self.dir);
            change(&mut s.pc_link);
            if let Err(e) = s.save(&self.dir) {
                tracing::warn!("PC audio link: the settings cannot be saved ({})", e.kind());
            }
            s
        };
        (self.after)(&s);
    }
}

/// The receiving PC's headset microphone on its way to the paired sending
/// PCs that ask for it: the receive run puts its [`MicFeed`] here, the
/// microphone paths (the classic voice link, LE Audio) push into it
#[derive(Debug, Default)]
pub struct RemoteMic {
    feed: Mutex<Option<MicFeed>>,
    /// A sending PC in a slot asks for it (from the receiver's status)
    wanted: AtomicBool,
}

impl RemoteMic {
    /// A paired sending PC asks for the headset microphone now
    pub fn wanted(&self) -> bool {
        self.wanted.load(Ordering::Relaxed)
    }

    /// Microphone PCM (interleaved s16 of `channels`, 1 or 2, at `rate`)
    /// for the sending PCs. On the microphone's thread: never waits or
    /// allocates (a feed being swapped right now skips this packet).
    pub fn push(&self, rate: u32, channels: u16, pcm: &[i16]) {
        if !self.wanted() {
            return;
        }
        if let Ok(mut feed) = self.feed.try_lock()
            && let Some(f) = feed.as_mut()
        {
            f.push(rate, channels, pcm);
        }
    }

    fn set_feed(&self, feed: Option<MicFeed>) {
        *self.feed.lock().unwrap_or_else(|e| e.into_inner()) = feed;
    }

    fn set_wanted(&self, on: bool) {
        if self.wanted.swap(on, Ordering::Relaxed) != on {
            tracing::debug!(on, "PC audio link: a sending PC asks for the headset microphone");
        }
    }
}

/// The last pc_link.scan
#[derive(Default)]
struct Scan {
    running: bool,
    /// Counts the scans finished
    done: u64,
    found: Vec<lan_audio::Found>,
    /// As the state shows them
    listed: Vec<ipc::PcLinkFound>,
}

/// What the link's run, its methods and the service share
#[derive(Default)]
struct Shared {
    /// receive: the running receiver (pairing opens on it)
    receiver: Mutex<Option<Receiver>>,
    /// The keys (None: no store, see [`PcLink::set_store`])
    keys: Mutex<Option<KeyStore>>,
    owner: Mutex<Option<Arc<dyn Owner>>>,
    scan: Mutex<Scan>,
    scan_done: Condvar,
    /// The last pairing, on either side
    progress: Mutex<Option<ipc::PcLinkPairProgress>>,
    /// A pc_link.pair runs
    pairing: AtomicBool,
    events: Mutex<Option<mpsc::Sender<ServiceEvent>>>,
    mic: Arc<RemoteMic>,
}

impl Shared {
    fn owner(&self) -> Option<Arc<dyn Owner>> {
        self.owner.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    fn changed(&self) {
        if let Some(tx) = self.events.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            let _ = tx.send(ServiceEvent::PcLink);
        }
    }

    fn set_progress(&self, p: Option<ipc::PcLinkPairProgress>) {
        *self.progress.lock().unwrap_or_else(|e| e.into_inner()) = p;
        self.changed();
    }

    /// Keeps a PC that paired: its key now, the settings' list on a thread
    /// of its own (the settings may be busy; the caller may be a run's
    /// thread, which a settings change may wait for)
    fn keep(self: &Arc<Self>, p: &lan_audio::Pairing) -> Result<ipc::PcLinkPaired, std::io::Error> {
        {
            let mut keys = self.keys.lock().unwrap_or_else(|e| e.into_inner());
            let Some(k) = keys.as_mut() else {
                return Err(std::io::Error::other("no key store"));
            };
            k.insert(p.peer_id, &p.key)?;
        }
        let entry = ipc::PcLinkPaired { id: lan_audio::id_to_hex(&p.peer_id), name: p.name.clone() };
        {
            let mut scan = self.scan.lock().unwrap_or_else(|e| e.into_inner());
            scan.listed.iter_mut().filter(|f| f.id == entry.id).for_each(|f| f.paired = true);
        }
        Ok(entry)
    }

    fn has_key(&self, id: &PeerId) -> bool {
        self.keys.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|k| k.key(id).is_some())
    }

    /// Takes back a key [`Shared::keep`] kept (its listing could not follow)
    fn unkeep(&self, id: &PeerId) {
        if let Some(k) = self.keys.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
            let _ = k.remove(id);
        }
    }
}

/// The link's run while it is in force
struct Run {
    config: Config,
    stop: Arc<AtomicBool>,
    report: Arc<Mutex<ipc::PcLinkState>>,
    /// receive: the port bound (0 until then)
    port: Arc<AtomicU16>,
    live: Arc<Live>,
    thread: Option<JoinHandle<()>>,
}

/// The config as it changes under a run (the microphone, the paired PCs)
struct Live {
    config: Mutex<Config>,
    generation: AtomicU64,
}

impl Live {
    /// The config, if it changed since `seen`
    fn changed(&self, seen: &mut u64) -> Option<Config> {
        let g = self.generation.load(Ordering::Acquire);
        if g == *seen {
            return None;
        }
        *seen = g;
        Some(self.config.lock().unwrap_or_else(|e| e.into_inner()).clone())
    }
}

impl Run {
    fn ended(&self) -> bool {
        self.thread.as_ref().is_none_or(|t| t.is_finished())
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// The link's place in the service
#[derive(Default)]
pub struct PcLink {
    run: Mutex<Option<Run>>,
    /// The command line's run, in place of the settings'
    forced: Mutex<Option<Config>>,
    shared: Arc<Shared>,
}

/// Why pc_link.pair failed
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairFailure {
    Pair(PairError),
    /// Not found on the network (nor at the typed address)
    NotFound,
    /// Another pc_link.pair runs
    Running,
    /// The key could not be stored
    Store,
}

impl PairFailure {
    /// The IPC error's code and message key
    pub fn codes(self) -> (&'static str, &'static str) {
        match self {
            PairFailure::Pair(PairError::BadCode) => ("pc_link.bad_code", "error.pc_link_bad_code"),
            PairFailure::Pair(PairError::WrongCode) => ("pc_link.wrong_code", "error.pc_link_wrong_code"),
            PairFailure::Pair(PairError::Closed) => ("pc_link.pairing_closed", "error.pc_link_pairing_closed"),
            PairFailure::Pair(PairError::Busy) | PairFailure::Running => ("pc_link.busy", "error.pc_link_busy"),
            PairFailure::Pair(PairError::NoAnswer) => ("pc_link.no_answer", "error.pc_link_no_answer"),
            PairFailure::Pair(PairError::Mismatch) => ("pc_link.mismatch", "error.pc_link_mismatch"),
            PairFailure::Pair(PairError::Io(_)) => ("pc_link.socket", "error.pc_link_socket"),
            PairFailure::NotFound => ("pc_link.not_found", "error.pc_link_not_found"),
            PairFailure::Store => ("pc_link.store_failed", "ipc.error.failed"),
        }
    }
}

/// pc_link.pairing_open on a PC that does not receive
pub const NOT_RECEIVING: (&str, &str) = ("pc_link.not_receiving", "error.pc_link_not_receiving");

/// Six ASCII digits (a typed code may have spaces around it)
fn code_ok(code: &str) -> bool {
    let code = code.trim();
    code.len() == 6 && code.bytes().all(|b| b.is_ascii_digit())
}

impl PcLink {
    /// The pairings are kept in `config_dir` (the keys) and by `owner` (the
    /// settings' list); the two are brought together now (a listed PC
    /// without a key is dropped, a key without a listed PC deleted)
    pub fn set_store(&self, config_dir: &Path, owner: Arc<dyn Owner>) {
        let mut keys = KeyStore::load(&crate::paths::pc_link_keys_file(config_dir));
        let mut listed = owner.link_settings().paired;
        let changed = keys.reconcile(&mut listed);
        *self.shared.keys.lock().unwrap_or_else(|e| e.into_inner()) = Some(keys);
        *self.shared.owner.lock().unwrap_or_else(|e| e.into_inner()) = Some(owner.clone());
        if changed {
            owner.update(&mut |s| s.paired.clone_from(&listed));
        }
    }

    /// The headset microphone's way to the sending PCs (receive role)
    pub fn remote_mic(&self) -> Arc<RemoteMic> {
        self.shared.mic.clone()
    }

    /// This installation as the other PCs see it: its id (made on first
    /// use; all zeros without a store) and the computer name. None while
    /// the paired PCs' file cannot be read (its id is not known).
    pub fn identity(&self) -> Option<lan_audio::Identity> {
        let id = match self.shared.keys.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
            Some(k) => k.id()?,
            None => [0; 16],
        };
        Some(lan_audio::Identity { id, name: computer_name() })
    }

    /// Reads the paired PCs' file again when it could not be read before;
    /// true once it is known. What a first read would have done is done
    /// then: the listed PCs and the keys brought together (on a thread of
    /// its own: the caller may hold the settings).
    fn keys_known(&self) -> bool {
        let mut listed = {
            let mut keys = self.shared.keys.lock().unwrap_or_else(|e| e.into_inner());
            let Some(k) = keys.as_mut() else { return true };
            if !k.unreadable() {
                return true;
            }
            let again = KeyStore::load(k.path());
            if again.unreadable() {
                return false;
            }
            tracing::info!("PC audio link: the paired PCs' file is readable again");
            *k = again;
            match self.shared.owner() {
                Some(o) => o.link_settings().paired,
                None => return true,
            }
        };
        let changed = self
            .shared
            .keys
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_mut()
            .is_some_and(|k| k.reconcile(&mut listed));
        if changed && let Some(owner) = self.shared.owner() {
            let _ = std::thread::Builder::new().name("pc-link-store".into()).spawn(move || {
                owner.update(&mut |s| s.paired.clone_from(&listed));
            });
        }
        true
    }

    /// The run the settings ask for; None while the link is off
    pub fn config(&self, s: &Settings) -> Option<Config> {
        let role = s.pc_link()?;
        if !self.keys_known() {
            return Some(Config::Waiting { role: if role == "send" { "send" } else { "receive" } });
        }
        let me = self.identity()?;
        let keys = self.shared.keys.lock().unwrap_or_else(|e| e.into_inner());
        match keys.as_ref() {
            Some(k) => Config::from_settings(s, me, k),
            None => Config::from_settings(s, me, &KeyStore::empty()),
        }
    }

    /// The paired PC `id` (32 hex digits) with its key, if it is listed and
    /// has one
    pub fn paired_with(&self, id: &str) -> Option<lan_audio::Pairing> {
        let id = lan_audio::id_from_hex(id)?;
        self.stored_pairings().into_iter().find(|p| p.peer_id == id)
    }

    /// The PCs of the settings' list that have a key
    pub fn stored_pairings(&self) -> Vec<lan_audio::Pairing> {
        let Some(owner) = self.shared.owner() else { return Vec::new() };
        let listed = owner.link_settings().paired;
        let keys = self.shared.keys.lock().unwrap_or_else(|e| e.into_inner());
        let Some(k) = keys.as_ref() else { return Vec::new() };
        listed
            .iter()
            .filter_map(|p| {
                let id = lan_audio::id_from_hex(&p.id)?;
                Some(lan_audio::Pairing { peer_id: id, name: p.name.clone(), key: k.key(&id)? })
            })
            .collect()
    }

    /// Runs `config` (the settings'; the command line's instead when it set
    /// one), or stops the run for None. A config that differs only in what
    /// a run takes as it goes keeps the run ([`Config::restarts`]).
    pub fn apply(&self, config: Option<Config>, events: &mpsc::Sender<ServiceEvent>) {
        *self.shared.events.lock().unwrap_or_else(|e| e.into_inner()) = Some(events.clone());
        let forced = self.forced.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let config = match forced {
            // The command line's receiving PC hears the stored PCs too
            Some(Config::Receive { port, me, mut pairings }) => {
                for p in self.stored_pairings() {
                    if !pairings.iter().any(|q| q.peer_id == p.peer_id) {
                        pairings.push(p);
                    }
                }
                Some(Config::Receive { port, me, pairings })
            }
            Some(f) => Some(f),
            None => config,
        };
        let mut slot = self.run.lock().unwrap_or_else(|e| e.into_inner());
        if let (Some(run), Some(c)) = (slot.as_mut(), config.as_ref())
            && !run.ended()
            && !run.config.restarts(c)
        {
            if run.config != *c {
                *run.live.config.lock().unwrap_or_else(|e| e.into_inner()) = c.clone();
                run.live.generation.fetch_add(1, Ordering::AcqRel);
                run.config = c.clone();
            }
            return;
        }
        if slot.is_none() && config.is_none() {
            return;
        }
        let old_role = slot.take().map(|r| r.config.role());
        if old_role != config.as_ref().map(Config::role) {
            *self.shared.progress.lock().unwrap_or_else(|e| e.into_inner()) = None;
        }
        if let Some(config) = config {
            tracing::info!("PC audio link: {} on", config.role());
            match start(config, self.shared.clone(), events.clone()) {
                Ok(run) => *slot = Some(run),
                Err(e) => tracing::warn!("PC audio link: cannot start its thread: {e}"),
            }
        } else if old_role.is_some() {
            tracing::info!("PC audio link: off");
        }
        drop(slot);
        let _ = events.send(ServiceEvent::PcLink);
    }

    /// The command line's run in place of the settings' from now on
    pub fn force(&self, config: Config, events: &mpsc::Sender<ServiceEvent>) {
        *self.forced.lock().unwrap_or_else(|e| e.into_inner()) = Some(config.clone());
        self.apply(Some(config), events);
    }

    /// Stops the run (the core ends)
    pub fn stop(&self) {
        let run = self.run.lock().unwrap_or_else(|e| e.into_inner()).take();
        drop(run);
    }

    /// The state; None while the link is off
    pub fn status(&self) -> Option<ipc::PcLinkState> {
        let mut state = {
            let slot = self.run.lock().unwrap_or_else(|e| e.into_inner());
            let run = slot.as_ref()?;
            run.report.lock().unwrap_or_else(|e| e.into_inner()).clone()
        };
        {
            let scan = self.shared.scan.lock().unwrap_or_else(|e| e.into_inner());
            state.scanning = scan.running;
            state.found.clone_from(&scan.listed);
        }
        state.pair_progress = self.shared.progress.lock().unwrap_or_else(|e| e.into_inner()).clone();
        Some(state)
    }

    /// receive: the UDP port it listens on, once bound
    pub fn local_port(&self) -> Option<u16> {
        let slot = self.run.lock().unwrap_or_else(|e| e.into_inner());
        slot.as_ref().map(|r| r.port.load(Ordering::Acquire)).filter(|&p| p != 0)
    }

    /// pc_link.scan: the receiving PCs on the local networks and at `host`
    /// (on `port`). Blocks for about 1.5 s: call it from a worker thread. A
    /// scan asked for while one runs waits for that one and gets its
    /// answer (scans asked for in a loop never run side by side).
    pub fn scan(&self, port: u16, host: Option<&str>) -> Vec<ipc::PcLinkFound> {
        let shared = &self.shared;
        {
            let mut scan = shared.scan.lock().unwrap_or_else(|e| e.into_inner());
            if scan.running {
                let done = scan.done;
                while scan.running && scan.done == done {
                    scan = shared.scan_done.wait(scan).unwrap_or_else(|e| e.into_inner());
                }
                return scan.listed.clone();
            }
            scan.running = true;
        }
        shared.changed();
        let host = host.map(str::trim).filter(|h| !h.is_empty());
        let (mut found, typed) = std::thread::scope(|s| {
            let typed = host.map(|h| {
                s.spawn(move || match resolve(h, port) {
                    Some(addr) => lan_audio::probe(&[addr], PROBE_TIMEOUT),
                    None => Vec::new(),
                })
            });
            let found = lan_audio::discover(port, lan_audio::DISCOVER_TIMEOUT);
            (found, typed.map(|t| t.join().unwrap_or_default()).unwrap_or_default())
        });
        for f in typed {
            if !found.iter().any(|g| g.id == f.id) {
                found.push(f);
            }
        }
        let paired = shared.owner().map(|o| o.link_settings().paired).unwrap_or_default();
        let listed: Vec<ipc::PcLinkFound> = found
            .iter()
            .map(|f| {
                let id = lan_audio::id_to_hex(&f.id);
                ipc::PcLinkFound {
                    paired: paired.iter().any(|p| p.id.eq_ignore_ascii_case(&id)),
                    id,
                    name: f.name.clone(),
                    address: f.addr.ip().to_string(),
                    pairing_open: f.pairing_open,
                }
            })
            .collect();
        tracing::debug!(found = listed.len(), "PC audio link: scan done");
        {
            let mut scan = shared.scan.lock().unwrap_or_else(|e| e.into_inner());
            scan.running = false;
            scan.done += 1;
            scan.found = found;
            scan.listed.clone_from(&listed);
        }
        shared.scan_done.notify_all();
        shared.changed();
        listed
    }

    /// pc_link.pair, on the sending PC: pairs with the receiving PC `id`
    /// with its `code`, at `host` when typed, else where the last scan
    /// found it, else found now (on `port`). Blocks up to about 12 s: call
    /// it from a worker thread. One at a time. The pairing is stored and
    /// added to the settings' list (and becomes `send_to` when none is).
    pub fn pair(&self, id: &str, code: &str, host: Option<&str>, port: u16) -> Result<ipc::PcLinkPaired, PairFailure> {
        if !code_ok(code) {
            return Err(PairFailure::Pair(PairError::BadCode));
        }
        let Some(peer) = lan_audio::id_from_hex(id) else { return Err(PairFailure::NotFound) };
        if self.shared.pairing.swap(true, Ordering::AcqRel) {
            return Err(PairFailure::Running);
        }
        let result = self.pair_one(peer, code, host, port);
        self.shared.pairing.store(false, Ordering::Release);
        result
    }

    fn pair_one(
        &self,
        peer: PeerId,
        code: &str,
        host: Option<&str>,
        port: u16,
    ) -> Result<ipc::PcLinkPaired, PairFailure> {
        let shared = &self.shared;
        let hex = lan_audio::id_to_hex(&peer);
        let known = {
            let scan = shared.scan.lock().unwrap_or_else(|e| e.into_inner());
            scan.found.iter().find(|f| f.id == peer).map(|f| (f.addr, f.name.clone()))
        };
        let progress = |name: &str, status: &str, error: Option<&str>| ipc::PcLinkPairProgress {
            id: hex.clone(),
            name: name.to_string(),
            status: status.into(),
            error: error.map(ipc::Msg::new),
        };
        let name = known.as_ref().map(|k| k.1.clone()).unwrap_or_default();
        shared.set_progress(Some(progress(&name, "pairing", None)));
        let fail = |f: PairFailure| {
            shared.set_progress(Some(progress(&name, "failed", Some(f.codes().1))));
            tracing::info!(failure = ?f, "PC audio link: pairing failed");
            Err(f)
        };
        let target = match host.map(str::trim).filter(|h| !h.is_empty()) {
            Some(h) => resolve(h, port),
            None => known.map(|k| k.0).or_else(|| lan_audio::find(port, &peer, &[], FIND_TIMEOUT).map(|f| f.addr)),
        };
        let Some(target) = target else { return fail(PairFailure::NotFound) };
        // The paired PCs' file cannot be read now: nothing could be kept
        let Some(me) = self.identity() else { return fail(PairFailure::Store) };
        let paired = match lan_audio::pair(target, &me, peer, code.trim(), PAIR_TIMEOUT) {
            Ok(p) => p,
            Err(e) => return fail(PairFailure::Pair(e)),
        };
        let entry = match shared.keep(&paired) {
            Ok(e) => e,
            Err(e) => {
                tracing::warn!("PC audio link: the key cannot be stored ({})", e.kind());
                return fail(PairFailure::Store);
            }
        };
        if let Some(owner) = shared.owner() {
            let e = entry.clone();
            owner.update(&mut |s| {
                s.paired.retain(|p| !p.id.eq_ignore_ascii_case(&e.id));
                s.paired.push(e.clone());
                if s.send_to.trim().is_empty() {
                    s.send_to.clone_from(&e.id);
                }
            });
        }
        tracing::info!("PC audio link: paired with a receiving PC");
        shared.set_progress(Some(progress(&entry.name, "paired", None)));
        Ok(entry)
    }

    /// pc_link.pairing_open, on the receiving PC: a new code, open for
    /// lan_audio::PAIRING_OPEN_FOR. The code is in this answer only: the
    /// state shows that pairing is open, never the code (every client
    /// reads the state).
    pub fn pairing_open(&self) -> Result<ipc::PcLinkPairingCode, (&'static str, &'static str)> {
        let code = {
            let r = self.shared.receiver.lock().unwrap_or_else(|e| e.into_inner());
            r.as_ref().ok_or(NOT_RECEIVING)?.open_pairing()
        };
        self.shared.set_progress(None);
        let seconds_left = seconds_left(code.remaining());
        Ok(ipc::PcLinkPairingCode { seconds_left, code: code.code, failures: 0 })
    }

    /// pc_link.pairing_close
    pub fn pairing_close(&self) {
        if let Some(r) = self.shared.receiver.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            r.close_pairing();
        }
    }

    /// pc_link.forget: the PC `id`'s key and listing go (and it is no
    /// longer `send_to`); a session with it ends at once. The key goes and
    /// the receiver stops accepting it whether it is listed or not (a PC
    /// that paired a moment ago may not be listed yet).
    pub fn forget(&self, id: &str) {
        let Some(peer) = lan_audio::id_from_hex(id) else { return };
        let hex = lan_audio::id_to_hex(&peer);
        if let Some(k) = self.shared.keys.lock().unwrap_or_else(|e| e.into_inner()).as_mut()
            && let Err(e) = k.remove(&peer)
        {
            tracing::warn!("PC audio link: the key cannot be deleted ({})", e.kind());
        }
        // The running receiver: its list without it, now
        let running = match self.run.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|r| &r.config) {
            Some(Config::Receive { pairings, .. }) => Some(pairings.clone()),
            _ => None,
        };
        if let Some(mut pairings) = running {
            pairings.retain(|p| p.peer_id != peer);
            if let Some(r) = self.shared.receiver.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
                r.set_pairings(pairings);
            }
        }
        {
            let mut scan = self.shared.scan.lock().unwrap_or_else(|e| e.into_inner());
            scan.listed.iter_mut().filter(|f| f.id == hex).for_each(|f| f.paired = false);
        }
        // Nothing listed under it: nothing to save (a client asking in a
        // loop writes nothing)
        let listed = |s: &ipc::PcLinkSettings| {
            s.paired.iter().any(|p| p.id.trim().eq_ignore_ascii_case(&hex))
                || s.send_to.trim().eq_ignore_ascii_case(&hex)
        };
        if let Some(owner) = self.shared.owner().filter(|o| listed(&o.link_settings())) {
            owner.update(&mut |s| {
                s.paired.retain(|p| !p.id.trim().eq_ignore_ascii_case(&hex));
                if s.send_to.trim().eq_ignore_ascii_case(&hex) {
                    s.send_to.clear();
                }
            });
        }
        tracing::info!("PC audio link: a paired PC forgotten");
    }
}

fn seconds_left(d: Duration) -> u32 {
    (d.as_millis().div_ceil(1000)) as u32
}

fn start(config: Config, shared: Arc<Shared>, events: mpsc::Sender<ServiceEvent>) -> std::io::Result<Run> {
    let stop = Arc::new(AtomicBool::new(false));
    let report =
        Arc::new(Mutex::new(ipc::PcLinkState { role: config.role().to_string(), ..ipc::PcLinkState::default() }));
    let port = Arc::new(AtomicU16::new(0));
    let live = Arc::new(Live { config: Mutex::new(config.clone()), generation: AtomicU64::new(0) });
    let ctx = Ctx { stop: stop.clone(), report: report.clone(), events, last: None };
    let thread = {
        let config = config.clone();
        let port = port.clone();
        let live = live.clone();
        std::thread::Builder::new().name("pc-link".into()).spawn(move || match config {
            Config::Send { host, port, source, me, pairing, mic } => {
                send_loop(SendRun { host, port, source, me, pairing, mic }, &live, ctx)
            }
            Config::Receive { port: wanted, me, pairings } => {
                receive_loop(wanted, me, pairings, &port, &live, &shared, ctx)
            }
            Config::Waiting { role } => waiting(role, ctx),
        })?
    };
    Ok(Run { config, stop, report, port, live, thread: Some(thread) })
}

/// What a run's thread reports through
struct Ctx {
    stop: Arc<AtomicBool>,
    report: Arc<Mutex<ipc::PcLinkState>>,
    events: mpsc::Sender<ServiceEvent>,
    /// When the state went out last
    last: Option<Instant>,
}

impl Ctx {
    fn stopping(&self) -> bool {
        self.stop.load(Ordering::Acquire)
    }

    /// The state goes out when it changed, else once a second
    fn publish(&mut self, state: ipc::PcLinkState) {
        let now = Instant::now();
        let changed = {
            let mut r = self.report.lock().unwrap_or_else(|e| e.into_inner());
            // The counters move all the time: they go out once a second
            let changed = without_counters(&r) != without_counters(&state);
            *r = state;
            changed
        };
        if changed || self.last.is_none_or(|t| now.duration_since(t) >= REPORT_EVERY) {
            self.last = Some(now);
            let _ = self.events.send(ServiceEvent::PcLink);
        }
    }

    /// Waits up to `d`, or until the run stops
    fn wait(&self, d: Duration) {
        let until = Instant::now() + d;
        while !self.stopping() {
            let now = Instant::now();
            if now >= until {
                break;
            }
            std::thread::sleep((until - now).min(TICK));
        }
    }
}

/// The state as it changes in its own right (not its counters)
fn without_counters(s: &ipc::PcLinkState) -> ipc::PcLinkState {
    ipc::PcLinkState {
        packets: 0,
        lost: 0,
        mic_packets: 0,
        mic_lost: 0,
        peers: s.peers.iter().map(|p| ipc::PcLinkPeer { packets: 0, lost: 0, ..p.clone() }).collect(),
        ..s.clone()
    }
}

fn error(key: &str) -> Option<ipc::Msg> {
    Some(ipc::Msg::new(key))
}

// ---------------------------------------------------------------------------
// Outputs opened off the audio threads
// ---------------------------------------------------------------------------

/// Where a sender's audio (receive) or the microphone (send) plays: a
/// render channel; a fake in the tests
pub(crate) trait Output: Send {
    /// Queues interleaved 16-bit bytes; never blocks or allocates
    fn push(&mut self, bytes: &[u8]) -> bool;
    /// It went (its renderer ended, or the agent was lost)
    fn gone(&self) -> bool;
    /// Closed on the run's thread (it may wait)
    fn close(self: Box<Self>);
}

impl Output for RenderChannel {
    fn push(&mut self, bytes: &[u8]) -> bool {
        RenderChannel::push(self, bytes)
    }

    fn gone(&self) -> bool {
        self.lost() || self.ended()
    }

    fn close(self: Box<Self>) {
        RenderChannel::close(*self, CLOSE_WAIT);
    }
}

/// An audio thread's asks of the run's thread
pub(crate) enum ToRun {
    /// A render channel for `slot` at `rate` with `channels`, answered
    /// with [`Opened`]
    Open { slot: usize, rate: u32, channels: u16 },
    /// Closes it (closing may wait)
    Close(Box<dyn Output>),
}

/// The run's answer to [`ToRun::Open`] (None: it did not open)
pub(crate) struct Opened {
    slot: usize,
    rate: u32,
    channels: u16,
    output: Option<Box<dyn Output>>,
}

/// An audio thread's end of the asks
pub(crate) struct Asks {
    to_run: mpsc::Sender<ToRun>,
    opened: mpsc::Receiver<Opened>,
    /// [`REOPEN_EVERY`] (shorter in the tests)
    reopen: Duration,
}

impl Asks {
    pub(crate) fn new(to_run: mpsc::Sender<ToRun>, opened: mpsc::Receiver<Opened>, reopen: Duration) -> Asks {
        Asks { to_run, opened, reopen }
    }

    fn close(&self, output: Box<dyn Output>) {
        let _ = self.to_run.send(ToRun::Close(output));
    }
}

/// One output of an audio thread: asked for over [`Asks`], one open in
/// flight whatever the other side does meanwhile (leaves, comes back,
/// another format), opened again no sooner than [`Asks::reopen`] after the
/// last open asked for
#[derive(Default)]
struct OutputSlot {
    active: bool,
    rate: u32,
    channels: u16,
    output: Option<Box<dyn Output>>,
    in_flight: bool,
    /// Not opened again before this (a failed or lost channel)
    next_open: Option<Instant>,
    /// The last open asked for (kept across a restart of the other side)
    last_open: Option<Instant>,
}

impl OutputSlot {
    fn join(&mut self, rate: u32, channels: u16) {
        self.active = true;
        self.rate = rate;
        self.channels = channels;
    }

    /// The audio's format now: a channel of another one is handed back
    fn format(&mut self, rate: u32, channels: u16, asks: &Asks) {
        if (self.rate, self.channels) != (rate, channels) {
            (self.rate, self.channels) = (rate, channels);
            self.hand_back(asks);
        }
    }

    /// The run's answer: kept where still wanted (`keep`: the owner wants
    /// it besides), else handed back
    fn answer(&mut self, o: Opened, keep: bool, now: Instant, asks: &Asks) {
        self.in_flight = false;
        let wanted = keep && self.active && (self.rate, self.channels) == (o.rate, o.channels) && self.output.is_none();
        match o.output {
            Some(out) if wanted => self.output = Some(out),
            Some(out) => asks.close(out),
            None => self.next_open = Some(now + asks.reopen),
        }
    }

    /// Hands back a channel that went; the next one after a while
    fn drop_gone(&mut self, now: Instant, asks: &Asks) {
        if self.output.as_ref().is_some_and(|o| o.gone()) {
            self.hand_back(asks);
            self.next_open = Some(now + asks.reopen);
        }
    }

    /// Asks for a channel when it has none and one is due
    fn ask(&mut self, slot: usize, now: Instant, asks: &Asks) {
        let due = self.next_open.is_none_or(|t| now >= t) && self.last_open.is_none_or(|t| now >= t + asks.reopen);
        if self.output.is_none() && !self.in_flight && due {
            self.in_flight = true;
            self.last_open = Some(now);
            let _ = asks.to_run.send(ToRun::Open { slot, rate: self.rate, channels: self.channels });
        }
    }

    /// Plays `pcm` (interleaved s16) through `bytes`; false without a channel
    fn play(&mut self, pcm: &[i16], bytes: &mut [u8]) -> bool {
        let Some(out) = self.output.as_mut() else { return false };
        let n = (pcm.len() * 2).min(bytes.len());
        for (b, v) in bytes[..n].as_chunks_mut::<2>().0.iter_mut().zip(pcm) {
            *b = v.to_le_bytes();
        }
        out.push(&bytes[..n]);
        true
    }

    fn leave(&mut self, asks: &Asks) {
        self.active = false;
        self.next_open = None;
        self.hand_back(asks);
    }

    fn hand_back(&mut self, asks: &Asks) {
        if let Some(out) = self.output.take() {
            asks.close(out);
        }
    }
}

/// Serves an audio thread's asks until `until` (checked before each one,
/// so a backlog never keeps the run from seeing a stop)
fn serve(
    asks: &mpsc::Receiver<ToRun>,
    answers: Option<&mpsc::Sender<Opened>>,
    until: Instant,
    stop: &AtomicBool,
    open: &dyn Fn(u32, u16) -> Option<Box<dyn Output>>,
) {
    loop {
        let now = Instant::now();
        if now >= until || stop.load(Ordering::Acquire) {
            break;
        }
        match asks.recv_timeout(until - now) {
            Ok(ToRun::Open { slot, rate, channels }) => {
                let output = open(rate, channels);
                if let Some(tx) = answers {
                    if let Err(mpsc::SendError(o)) = tx.send(Opened { slot, rate, channels, output })
                        && let Some(out) = o.output
                    {
                        out.close();
                    }
                } else if let Some(out) = output {
                    out.close();
                }
            }
            Ok(ToRun::Close(out)) => out.close(),
            Err(_) => break,
        }
    }
}

/// Closes what is still asked to be closed (the run ends)
fn drain(asks: &mpsc::Receiver<ToRun>) {
    while let Ok(m) = asks.try_recv() {
        if let ToRun::Close(out) = m {
            out.close();
        }
    }
}

// ---------------------------------------------------------------------------
// send
// ---------------------------------------------------------------------------

/// The send role's state: the sender's counters, or why it does not run
pub(crate) fn send_state(stats: Option<SenderStats>, error: Option<ipc::Msg>) -> ipc::PcLinkState {
    let stats = stats.unwrap_or_default();
    // A capture whose rate the link cannot carry sends nothing
    let error = error.or_else(|| stats.unsupported_format.then(|| ipc::Msg::new("error.pc_link_no_capture")));
    ipc::PcLinkState {
        role: "send".into(),
        error,
        answered: stats.answered,
        packets: stats.packets,
        lost: stats.lost,
        connected: stats.connected && stats.answered,
        mic_arriving: stats.mic_arriving,
        mic_packets: stats.mic_packets,
        mic_lost: stats.mic_lost,
        ..ipc::PcLinkState::default()
    }
}

/// The paired PCs' file cannot be read: reports it until the run stops
/// (the next apply reads the file again)
fn waiting(role: &str, mut ctx: Ctx) {
    let state = || ipc::PcLinkState {
        role: role.into(),
        error: error("error.pc_link_keys_unreadable"),
        ..ipc::PcLinkState::default()
    };
    ctx.publish(state());
    while !ctx.stopping() {
        ctx.wait(REPORT_EVERY);
        ctx.publish(state());
    }
}

/// Reports `key` until the run stops (nothing else to do)
fn idle(ctx: &mut Ctx, key: &str) {
    ctx.publish(send_state(None, error(key)));
    while !ctx.stopping() {
        ctx.wait(REPORT_EVERY);
        ctx.publish(send_state(None, error(key)));
    }
}

/// The receiving PC's address: an IP address (also with a port, or an IPv6
/// one in brackets) or a name; an IPv4 address first. None: not found.
pub fn resolve(host: &str, port: u16) -> Option<SocketAddr> {
    let host = host.trim();
    if let Ok(addr) = host.parse::<SocketAddr>() {
        return Some(addr);
    }
    if port == 0 {
        return None;
    }
    let bare = host.strip_prefix('[').and_then(|h| h.strip_suffix(']')).unwrap_or(host);
    let found: Vec<SocketAddr> = (bare, port).to_socket_addrs().ok()?.collect();
    found.iter().find(|a| a.is_ipv4()).or(found.first()).copied()
}

/// Resolves on a thread of its own (a name lookup may take seconds): a stop
/// meanwhile does not wait for it
fn resolve_unless_stopped(ctx: &Ctx, host: &str, port: u16) -> Option<Option<SocketAddr>> {
    let (tx, rx) = mpsc::channel();
    let host = host.to_string();
    let spawned = std::thread::Builder::new().name("pc-link-resolve".into()).spawn(move || {
        let _ = tx.send(resolve(&host, port));
    });
    if spawned.is_err() {
        return Some(None);
    }
    loop {
        match rx.recv_timeout(TICK) {
            Ok(found) => return Some(found),
            Err(RecvTimeoutError::Timeout) if !ctx.stopping() => {}
            Err(RecvTimeoutError::Timeout) => return None,
            Err(RecvTimeoutError::Disconnected) => return Some(None),
        }
    }
}

/// Looks for the paired PC on the network on a thread of its own: one look
/// at a time, a new one no sooner than [`FIND_EVERY`] after the last
#[derive(Default)]
struct Finder {
    answer: Option<mpsc::Receiver<Option<lan_audio::Found>>>,
    last: Option<Instant>,
}

impl Finder {
    fn due(&self, now: Instant) -> bool {
        self.answer.is_none() && self.last.is_none_or(|t| now >= t + FIND_EVERY)
    }

    /// Starts a look for `id`: at the typed address `at` only, else on
    /// every local network (on `port`)
    fn start(&mut self, port: u16, id: PeerId, at: Option<SocketAddr>, now: Instant) {
        let (tx, rx) = mpsc::channel();
        let spawned = std::thread::Builder::new().name("pc-link-find".into()).spawn(move || {
            let found = match at {
                Some(at) => lan_audio::probe(&[at], FIND_TIMEOUT).into_iter().find(|f| f.id == id),
                None => lan_audio::find(port, &id, &[], FIND_TIMEOUT),
            };
            let _ = tx.send(found);
        });
        self.last = Some(now);
        if spawned.is_ok() {
            self.answer = Some(rx);
        }
    }

    /// The look's answer once it is done: Some(None) not found
    fn take(&mut self) -> Option<Option<lan_audio::Found>> {
        let rx = self.answer.as_ref()?;
        let got = match rx.try_recv() {
            Ok(f) => f,
            Err(mpsc::TryRecvError::Empty) => return None,
            Err(mpsc::TryRecvError::Disconnected) => None,
        };
        self.answer = None;
        Some(got)
    }
}

/// The name the other PC shows: this PC's
fn computer_name() -> String {
    win_sys::computer::computer_name().or_else(|| std::env::var("COMPUTERNAME").ok()).unwrap_or_default()
}

/// Hands the sender's sink to a capture and back when that capture ends
/// (dropped with its thread), so that the next capture feeds the same
/// sender: the receiving PC keeps it in its slot
struct Lent {
    sink: Option<lan_audio::CaptureSink>,
    back: mpsc::Sender<lan_audio::CaptureSink>,
}

impl Sink for Lent {
    fn audio(&mut self, data: &[u8], frames: usize, format: Format) {
        if let Some(s) = &mut self.sink {
            s.audio(data, frames, format);
        }
    }

    fn silence(&mut self, frames: usize, format: Format) {
        if let Some(s) = &mut self.sink {
            s.silence(frames, format);
        }
    }
}

impl Drop for Lent {
    fn drop(&mut self) {
        if let Some(s) = self.sink.take() {
            let _ = self.back.send(s);
        }
    }
}

/// A capture of this PC's audio for the link
struct Captured {
    running: Running,
    /// The default output it was opened on (System Loopback)
    default: Option<String>,
}

fn open_capture(
    source: SendSource,
    mut sink: lan_audio::CaptureSink,
    back: &mpsc::Sender<lan_audio::CaptureSink>,
) -> Option<Captured> {
    let (what, default) = match source {
        SendSource::Loopback => (Source::SystemLoopback, session_host::devices::default_render_device()),
        SendSource::TestTone => (crate::measure::tone_source(), None),
    };
    let options = CaptureOptions {
        preferred_rate: Some(CAPTURE_RATE),
        // Silence goes out as zeros: the receiving PC keeps following this
        // PC's clock
        fill_silence: true,
        raw: false,
        silence_behind: false,
    };
    // Through the session agent when the core runs as a service
    let capture = match Capture::open(&what, &options) {
        Ok(c) => c,
        Err(e) => {
            tracing::debug!("PC audio link: the capture did not open ({e})");
            let _ = back.send(sink);
            return None;
        }
    };
    // More than two channels are mixed down by their speakers
    sink.set_channel_mask(capture.channel_mask());
    let lent = Box::new(Lent { sink: Some(sink), back: back.clone() });
    let f = capture.format();
    match capture.start(lent) {
        Ok(running) => {
            tracing::info!("PC audio link: capturing at {} Hz, {} channels", f.sample_rate, f.channels);
            Some(Captured { running, default })
        }
        Err(e) => {
            tracing::debug!("PC audio link: the capture did not start ({e})");
            None
        }
    }
}

/// The receiving PC's microphone on the sending PC, on the send thread:
/// one render channel, opened and closed by the run's thread as the
/// receive side's are ([`OutputSlot`])
pub(crate) struct MicPlayer {
    slot: OutputSlot,
    asks: Asks,
    /// Bumped by the run when the output changes: the channel is handed
    /// back and opened again there
    target: Arc<AtomicU32>,
    seen: u32,
    bytes: [u8; MAX_FRAMES * FRAME_BYTES],
}

impl MicPlayer {
    pub(crate) fn new(asks: Asks, target: Arc<AtomicU32>) -> MicPlayer {
        let seen = target.load(Ordering::Acquire);
        MicPlayer { slot: OutputSlot::default(), asks, target, seen, bytes: [0; MAX_FRAMES * FRAME_BYTES] }
    }

    fn take_opened(&mut self, now: Instant) {
        while let Ok(o) = self.asks.opened.try_recv() {
            self.slot.answer(o, true, now, &self.asks);
        }
    }
}

impl MicHandler for MicPlayer {
    fn joined(&mut self, rate: u32, channels: u16) {
        self.take_opened(Instant::now());
        self.slot.format(rate, channels, &self.asks);
        self.slot.join(rate, channels);
    }

    fn audio(&mut self, rate: u32, channels: u16, pcm: &[i16]) {
        let now = Instant::now();
        self.take_opened(now);
        let target = self.target.load(Ordering::Acquire);
        if target != self.seen {
            self.seen = target;
            self.slot.hand_back(&self.asks);
            self.slot.next_open = None;
        }
        self.slot.format(rate, channels, &self.asks);
        self.slot.drop_gone(now, &self.asks);
        self.slot.ask(0, now, &self.asks);
        self.slot.play(pcm, &mut self.bytes);
    }

    fn left(&mut self) {
        self.take_opened(Instant::now());
        self.slot.leave(&self.asks);
    }

    /// A channel opened after the microphone left is handed back now, not
    /// when the microphone comes again
    fn tick(&mut self) {
        self.take_opened(Instant::now());
    }
}

impl Drop for MicPlayer {
    fn drop(&mut self) {
        self.slot.active = false;
        self.take_opened(Instant::now());
        self.slot.hand_back(&self.asks);
    }
}

/// The microphone's render channel on `device` ("" the default output; a
/// WAV file at that path with `file`, the command line's test switch)
fn open_mic_output(rate: u32, channels: u16, device: &str, file: bool) -> Result<Box<dyn Output>, String> {
    let format = Format { sample_rate: rate, channels, sample_format: SampleFormat::I16 };
    let target = if file {
        RenderTarget::Wav { path: PathBuf::from(device) }
    } else {
        RenderTarget::Endpoint { device_id: device.to_string(), prefill_ms: PREFILL_MS }
    };
    session_host::host::render::open_render(format, target)
        .map(|ch| Box::new(ch) as Box<dyn Output>)
        .map_err(|e| e.to_string())
}

/// Whether the sending PC asks for the microphone: always while the setting
/// is on, or (a virtual cable as its output) only while an app records
/// from the cable's other side
enum MicDemand {
    Off,
    Always,
    Recording(crate::voice::AutoWatch),
}

impl MicDemand {
    fn new(mic: &MicConfig) -> MicDemand {
        if !mic.on {
            return MicDemand::Off;
        }
        let output = mic.output.as_str();
        let recordable = !output.is_empty()
            && !mic.file
            && matches!(session_host::activity::mic_capture_active(output), Ok(Some(_)));
        if recordable {
            tracing::info!("PC audio link: the microphone is asked for while an app records from its output");
            MicDemand::Recording(crate::voice::AutoWatch::default())
        } else {
            MicDemand::Always
        }
    }

    fn wanted(&mut self, output: &str, now: Instant) -> bool {
        match self {
            MicDemand::Off => false,
            MicDemand::Always => true,
            MicDemand::Recording(w) => w.poll(Some(output), now, None, false),
        }
    }
}

/// What a send run starts with
struct SendRun {
    host: String,
    port: u16,
    source: SendSource,
    me: lan_audio::Identity,
    pairing: Option<lan_audio::Pairing>,
    mic: MicConfig,
}

/// The send role's state besides the sender's counters
#[derive(Default)]
struct SendNotes {
    socket_failed: bool,
    /// The receiving PC was not found when last looked for
    not_found: bool,
    /// It answers discovery at the address sent to, but not this PC
    not_accepted: bool,
}

fn send_loop(run: SendRun, live: &Live, mut ctx: Ctx) {
    let SendRun { host, port, source, me, pairing, mut mic } = run;
    let Some(pairing) = pairing else {
        idle(&mut ctx, "error.pc_link_not_paired");
        return;
    };
    let peer = pairing.peer_id;
    let typed = !host.is_empty();
    let mut finder = Finder::default();
    let mut notes = SendNotes::default();
    let mut target = if typed {
        loop {
            let Some(found) = resolve_unless_stopped(&ctx, &host, port) else { return };
            if let Some(addr) = found {
                break addr;
            }
            tracing::info!("PC audio link: the receiving PC's address was not found");
            ctx.publish(send_state(None, error("error.pc_link_unresolved")));
            ctx.wait(RETRY_EVERY);
            if ctx.stopping() {
                return;
            }
        }
    } else {
        loop {
            if ctx.stopping() {
                return;
            }
            let now = Instant::now();
            if finder.due(now) {
                finder.start(port, peer, None, now);
            }
            match finder.take() {
                Some(Some(f)) => break f.addr,
                Some(None) if !std::mem::replace(&mut notes.not_found, true) => {
                    tracing::info!("PC audio link: the paired PC was not found on the network");
                }
                _ => {}
            }
            let error = notes.not_found.then(|| ipc::Msg::new("error.pc_link_not_found"));
            ctx.publish(send_state(None, error));
            ctx.wait(TICK);
        }
    };
    notes.not_found = false;
    tracing::info!("PC audio link: sending ({})", if target.is_ipv4() { "IPv4" } else { "IPv6" });
    let shown_address = |t: &SocketAddr| if typed { host.clone() } else { t.ip().to_string() };
    // The microphone: its output, as the run's thread opens it
    let mic_device = Mutex::new((mic.output.clone(), mic.file));
    let mic_target = Arc::new(AtomicU32::new(0));
    let mic_failed = AtomicBool::new(false);
    let open_mic = |rate: u32, channels: u16| -> Option<Box<dyn Output>> {
        let (device, file) = mic_device.lock().unwrap_or_else(|e| e.into_inner()).clone();
        match open_mic_output(rate, channels, &device, file) {
            Ok(out) => {
                if mic_failed.swap(false, Ordering::Relaxed) {
                    tracing::info!("PC audio link: the microphone's output opened");
                }
                Some(out)
            }
            // The error may name the output: not logged
            Err(_) => {
                if !mic_failed.swap(true, Ordering::Relaxed) {
                    tracing::warn!("PC audio link: the microphone's output did not open");
                }
                None
            }
        }
    };
    let mut demand = MicDemand::new(&mic);
    let mut want_mic = false;
    let (to_run_tx, to_run_rx) = mpsc::channel::<ToRun>();
    let mut opened_tx: Option<mpsc::Sender<Opened>> = None;
    let (back_tx, back_rx) = mpsc::channel();
    let mut sender: Option<lan_audio::Sender> = None;
    let mut sink: Option<lan_audio::CaptureSink> = None;
    let mut capture: Option<Captured> = None;
    let mut next_sender = Instant::now();
    let mut next_capture = Instant::now();
    let mut next_check = Instant::now() + RETRY_EVERY;
    let mut last_answer = Instant::now();
    let mut seen = 0u64;
    while !ctx.stopping() {
        let now = Instant::now();
        // The microphone's settings changed: taken as they are
        if let Some(Config::Send { mic: m, .. }) = live.changed(&mut seen)
            && m != mic
        {
            if (&m.output, m.file) != (&mic.output, mic.file) {
                *mic_device.lock().unwrap_or_else(|e| e.into_inner()) = (m.output.clone(), m.file);
                mic_target.fetch_add(1, Ordering::AcqRel);
                mic_failed.store(false, Ordering::Relaxed);
            }
            demand = MicDemand::new(&m);
            mic = m;
        }
        let want = demand.wanted(&mic.output, now);
        if want != want_mic {
            want_mic = want;
            tracing::info!(want, "PC audio link: asking for the receiving PC's microphone");
            if let Some(s) = &sender {
                s.set_want_mic(want);
            }
        }
        if sender.is_none() && now >= next_sender {
            let config = SenderConfig { target, me: me.clone(), pairing: pairing.clone(), want_mic };
            let (otx, orx) = mpsc::channel();
            let player = MicPlayer::new(Asks::new(to_run_tx.clone(), orx, REOPEN_EVERY), mic_target.clone());
            match lan_audio::Sender::start(config, Some(Box::new(player))) {
                Ok((s, k)) => {
                    sender = Some(s);
                    sink = Some(k);
                    opened_tx = Some(otx);
                    notes.socket_failed = false;
                    last_answer = now;
                }
                Err(e) => {
                    tracing::warn!(kind = ?e.kind(), "PC audio link: the socket did not open");
                    notes.socket_failed = true;
                    next_sender = now + RETRY_EVERY;
                }
            }
        }
        // Ended (the device went, the agent was lost), or the default output
        // changed: opened again
        if let Some(c) = &capture {
            let mut reopen = c.running.ended();
            if reopen {
                tracing::info!("PC audio link: the capture ended ({:?}), opening it again", c.running.end_reason());
            } else if source == SendSource::Loopback && now >= next_check {
                next_check = now + RETRY_EVERY;
                if session_host::devices::default_render_device() != c.default {
                    tracing::info!("PC audio link: another default output, capturing it");
                    reopen = true;
                }
            }
            if reopen {
                capture = None;
                next_capture = now;
            }
        }
        if capture.is_none() && sender.is_some() {
            while let Ok(k) = back_rx.try_recv() {
                sink = Some(k);
            }
            match sink.take() {
                Some(k) if now >= next_capture => {
                    capture = open_capture(source, k, &back_tx);
                    if capture.is_none() {
                        // The sink came back with the failed capture
                        sink = back_rx.try_recv().ok();
                        next_capture = now + RETRY_EVERY;
                    }
                    next_check = now + RETRY_EVERY;
                }
                Some(k) => sink = Some(k),
                // Not back (a capture thread that did not end): a new sender
                None => {
                    tracing::debug!("PC audio link: the sender's sink did not come back, a new sender");
                    sender = None;
                    next_sender = now;
                    continue;
                }
            }
        }
        let stats = sender.as_ref().map(lan_audio::Sender::stats);
        // The receiving PC stopped answering: looked for again (a new
        // address), or it answers discovery but does not take this PC
        if stats.is_some_and(|s| s.answered) {
            last_answer = now;
            notes.not_found = false;
            notes.not_accepted = false;
        } else if sender.is_some() && now >= last_answer + SILENT_FOR && finder.due(now) {
            finder.start(port, peer, typed.then_some(target), now);
        }
        match finder.take() {
            Some(Some(f)) if !typed && f.addr != target => {
                tracing::info!("PC audio link: the receiving PC has another address now");
                target = f.addr;
                if let Some(s) = &sender {
                    s.set_target(target);
                }
                last_answer = now;
                notes.not_found = false;
            }
            Some(Some(_)) => {
                notes.not_found = false;
                if !std::mem::replace(&mut notes.not_accepted, true) {
                    tracing::info!("PC audio link: the receiving PC answers, but does not accept this PC");
                }
            }
            Some(None) => {
                notes.not_accepted = false;
                if !std::mem::replace(&mut notes.not_found, true) {
                    tracing::info!("PC audio link: the receiving PC does not answer and was not found");
                }
            }
            None => {}
        }
        let error = if notes.socket_failed {
            error("error.pc_link_socket")
        } else if notes.not_found {
            error("error.pc_link_not_found")
        } else if notes.not_accepted {
            error("error.pc_link_not_accepted")
        } else if sender.is_some() && capture.is_none() {
            error("error.pc_link_no_capture")
        } else {
            None
        };
        let mut state = send_state(stats, error);
        state.target_address = shown_address(&target);
        state.mic_error =
            (mic.on && mic_failed.load(Ordering::Relaxed)).then(|| ipc::Msg::new("error.pc_link_mic_output_missing"));
        ctx.publish(state);
        serve(&to_run_rx, opened_tx.as_ref(), Instant::now() + TICK, &ctx.stop, &open_mic);
    }
    // The capture first: its thread holds the sender's sink
    drop(capture);
    if let Some(s) = &sender {
        let st = s.stats();
        tracing::info!(packets = st.packets, lost = st.lost, errors = st.send_errors, "PC audio link: send stopped");
    }
    // The microphone's player hands its channel back as the sender ends
    drop(sender);
    drop(opened_tx);
    drain(&to_run_rx);
}

// ---------------------------------------------------------------------------
// receive
// ---------------------------------------------------------------------------

/// The stream's feed (`audio_capture::received`; a fake in the tests)
pub(crate) trait Direct: Send {
    /// Puts the audio in the feed; false (nothing kept) while no stream
    /// reads it
    fn offer(&mut self, rate: u32, pcm: &[i16]) -> bool;
    /// The sender of the feed changed or left: the stream starts over
    fn clear(&mut self);
}

/// The PC audio link's feed of `audio_capture::received`
struct LinkFeed;

impl Direct for LinkFeed {
    fn offer(&mut self, rate: u32, pcm: &[i16]) -> bool {
        Origin::PcLink.offer(rate, pcm)
    }

    fn clear(&mut self) {
        Origin::PcLink.clear();
    }
}

/// What the handler tells the state
#[derive(Default)]
pub(crate) struct Playing {
    slots: [AtomicBool; MAX_PEERS],
}

impl Playing {
    fn get(&self) -> [bool; MAX_PEERS] {
        std::array::from_fn(|i| self.slots[i].load(Ordering::Relaxed))
    }
}

/// Each sender's audio, on the receive thread: never waits, allocates only
/// when a channel is asked for or handed back (not per packet)
pub(crate) struct Handler {
    slots: [OutputSlot; MAX_PEERS],
    /// The slot whose audio goes to the stream
    direct_slot: Option<usize>,
    direct: Box<dyn Direct>,
    asks: Asks,
    playing: Arc<Playing>,
    /// The stream's feed holds audio of a sender no longer direct: cleared
    /// at most once a second (a sender restarting on every packet does not
    /// clear it on every packet)
    feed_stale: bool,
    last_clear: Option<Instant>,
    bytes: [u8; MAX_FRAMES * FRAME_BYTES],
}

impl Handler {
    pub(crate) fn new(direct: Box<dyn Direct>, asks: Asks, playing: Arc<Playing>) -> Handler {
        Handler {
            slots: Default::default(),
            direct_slot: None,
            direct,
            asks,
            playing,
            feed_stale: false,
            last_clear: None,
            bytes: [0; MAX_FRAMES * FRAME_BYTES],
        }
    }

    /// Takes the channels the run opened: kept where still wanted (the
    /// sender there, at that rate, not sent to the stream), else closed
    fn take_opened(&mut self, now: Instant) {
        while let Ok(o) = self.asks.opened.try_recv() {
            let direct = self.direct_slot == Some(o.slot);
            self.slots[o.slot].answer(o, !direct, now, &self.asks);
        }
    }

    /// The feed of a sender no longer direct is cleared, unless it was
    /// cleared within the last second (then at a later tick)
    fn clear_feed_if_due(&mut self, now: Instant) {
        if self.feed_stale && self.last_clear.is_none_or(|t| now >= t + self.asks.reopen) {
            self.direct.clear();
            self.feed_stale = false;
            self.last_clear = Some(now);
        }
    }

    fn lowest_active(&self) -> Option<usize> {
        self.slots.iter().position(|s| s.active)
    }

    fn stop_direct(&mut self, now: Instant) {
        if self.direct_slot.take().is_some() {
            tracing::debug!("PC audio link: no stream takes the first sender's audio, playing it here");
            self.feed_stale = true;
            self.clear_feed_if_due(now);
        }
    }
}

impl PeerHandler for Handler {
    fn joined(&mut self, slot: usize, rate: u32) {
        self.slots[slot].join(rate, 2);
    }

    fn audio(&mut self, slot: usize, rate: u32, pcm: &[i16]) {
        let now = Instant::now();
        self.take_opened(now);
        // Another rate: a channel of that rate (opened no sooner than the
        // last open allows)
        self.slots[slot].format(rate, 2, &self.asks);
        // The first sender's audio to the stream while one reads it
        if self.lowest_active() == Some(slot) {
            if self.direct_slot.is_some_and(|d| d != slot) {
                self.stop_direct(now);
            }
            if self.direct.offer(rate, pcm) {
                if self.direct_slot.is_none() {
                    tracing::debug!(slot, "PC audio link: a stream sends this sender's audio on, its output closed");
                    self.direct_slot = Some(slot);
                    // What another sender left in it: cleared if due, else
                    // it plays out (the feed keeps a second at most)
                    self.clear_feed_if_due(now);
                    self.feed_stale = false;
                }
                let s = &mut self.slots[slot];
                s.next_open = None;
                s.hand_back(&self.asks);
                self.playing.slots[slot].store(true, Ordering::Relaxed);
                return;
            }
        }
        if self.direct_slot == Some(slot) {
            self.stop_direct(now);
        }
        let s = &mut self.slots[slot];
        s.drop_gone(now, &self.asks);
        s.ask(slot, now, &self.asks);
        let playing = s.play(pcm, &mut self.bytes);
        self.playing.slots[slot].store(playing, Ordering::Relaxed);
    }

    fn left(&mut self, slot: usize) {
        self.slots[slot].leave(&self.asks);
        if self.direct_slot == Some(slot) {
            self.stop_direct(Instant::now());
        }
        self.playing.slots[slot].store(false, Ordering::Relaxed);
    }

    /// A channel opened for a sender that left meanwhile is closed now, not
    /// at the next packet; a stale feed is cleared once due
    fn tick(&mut self) {
        let now = Instant::now();
        self.take_opened(now);
        if self.direct_slot.is_none() {
            self.clear_feed_if_due(now);
        }
    }
}

impl Drop for Handler {
    fn drop(&mut self) {
        for s in &mut self.slots {
            s.hand_back(&self.asks);
        }
        if self.direct_slot.take().is_some() || self.feed_stale {
            self.direct.clear();
        }
    }
}

/// The receive role's state
pub(crate) fn receive_state(
    peers: &[PeerInfo],
    playing: [bool; MAX_PEERS],
    direct: bool,
    error: Option<ipc::Msg>,
) -> ipc::PcLinkState {
    let mut peers: Vec<&PeerInfo> = peers.iter().filter(|p| p.slot < MAX_PEERS).collect();
    peers.sort_by_key(|p| p.slot);
    ipc::PcLinkState {
        role: "receive".into(),
        error,
        direct,
        peers: peers
            .into_iter()
            .map(|p| ipc::PcLinkPeer {
                id: lan_audio::id_to_hex(&p.id),
                name: p.name.clone(),
                packets: p.packets,
                lost: p.lost,
                playing: playing[p.slot],
                mic: p.wants_mic && p.mic_packets > 0,
            })
            .collect(),
        ..ipc::PcLinkState::default()
    }
}

/// A render channel on Windows' default output for a sender at `rate`
fn open_output(rate: u32, channels: u16) -> Option<Box<dyn Output>> {
    let format = Format { sample_rate: rate, channels, sample_format: SampleFormat::I16 };
    let target = RenderTarget::Endpoint { device_id: String::new(), prefill_ms: PREFILL_MS };
    match session_host::host::render::open_render(format, target) {
        Ok(ch) => Some(Box::new(ch)),
        Err(e) => {
            tracing::warn!("PC audio link: the output did not open ({e})");
            None
        }
    }
}

/// Pairing on the receiving PC as the run follows it (never its code)
#[derive(Default)]
pub(crate) struct PairingWatch {
    /// When the open code it counts the failures of closes (each code has
    /// its own deadline)
    until: Option<Instant>,
    failures: u32,
}

impl PairingWatch {
    /// One event of the receiver; the progress to show, if it changes.
    /// `keep` stores a PC that paired (its listing on).
    pub(crate) fn event(
        &mut self,
        e: PairingEvent,
        keep: &mut dyn FnMut(&lan_audio::Pairing) -> bool,
    ) -> Option<ipc::PcLinkPairProgress> {
        let failed = |key: &str| ipc::PcLinkPairProgress {
            status: "failed".into(),
            error: Some(ipc::Msg::new(key)),
            ..ipc::PcLinkPairProgress::default()
        };
        match e {
            PairingEvent::Paired(p) => {
                let stored = keep(&p);
                tracing::info!(stored, "PC audio link: a sending PC paired");
                Some(ipc::PcLinkPairProgress {
                    id: lan_audio::id_to_hex(&p.peer_id),
                    name: p.name.clone(),
                    status: if stored { "paired" } else { "failed" }.into(),
                    // Its key could not be kept: not paired after all
                    error: (!stored).then(|| ipc::Msg::new("ipc.error.failed")),
                })
            }
            PairingEvent::WrongCode { failures } => {
                self.failures = failures;
                None
            }
            PairingEvent::Closed(PairingClosed::TooManyAttempts) => {
                tracing::info!("PC audio link: pairing closed after wrong codes");
                Some(failed("error.pc_link_pairing_attempts"))
            }
            PairingEvent::Closed(PairingClosed::Expired) => Some(failed("error.pc_link_pairing_timed_out")),
            PairingEvent::Closed(PairingClosed::Paired | PairingClosed::Cancelled) => None,
        }
    }

    /// The state's view of open pairing, from the open code's deadline
    /// (the code itself is not taken)
    pub(crate) fn shown(&mut self, until: Option<Instant>) -> Option<ipc::PcLinkPairingOpen> {
        let until = until?;
        if self.until != Some(until) {
            self.until = Some(until);
            self.failures = 0;
        }
        let left = until.saturating_duration_since(Instant::now());
        Some(ipc::PcLinkPairingOpen { seconds_left: seconds_left(left), failures: self.failures })
    }
}

fn receive_loop(
    wanted: u16,
    me: lan_audio::Identity,
    mut pairings: Vec<lan_audio::Pairing>,
    bound: &AtomicU16,
    live: &Live,
    shared: &Arc<Shared>,
    mut ctx: Ctx,
) {
    let playing = Arc::new(Playing::default());
    let (to_run_tx, to_run_rx) = mpsc::channel::<ToRun>();
    let mut opened_tx: Option<mpsc::Sender<Opened>> = None;
    let mut next_bind = Instant::now();
    let mut error: Option<ipc::Msg> = None;
    let mut watch = PairingWatch::default();
    let mut seen = 0u64;
    let receiver = || shared.receiver.lock().unwrap_or_else(|e| e.into_inner());
    while !ctx.stopping() {
        let now = Instant::now();
        // The paired PCs changed (one paired, one forgotten): taken at once
        if let Some(Config::Receive { pairings: p, .. }) = live.changed(&mut seen)
            && p != pairings
        {
            pairings = p;
            if let Some(r) = receiver().as_ref() {
                r.set_pairings(pairings.clone());
            }
        }
        if receiver().is_none() && now >= next_bind {
            let (tx, rx) = mpsc::channel();
            let asks = Asks::new(to_run_tx.clone(), rx, REOPEN_EVERY);
            let handler = Handler::new(Box::new(LinkFeed), asks, playing.clone());
            let config = lan_audio::ReceiverConfig { port: wanted, me: me.clone(), pairings: pairings.clone() };
            match Receiver::start(config, Box::new(handler)) {
                Ok(r) => {
                    bound.store(r.local_port(), Ordering::Release);
                    shared.mic.set_feed(r.mic_feed());
                    *receiver() = Some(r);
                    opened_tx = Some(tx);
                    error = None;
                }
                Err(e) => {
                    let key = if e.kind() == std::io::ErrorKind::AddrInUse {
                        "error.pc_link_port_in_use"
                    } else {
                        "error.pc_link_socket"
                    };
                    if error.as_ref().is_none_or(|m| m.key != key) {
                        tracing::warn!(kind = ?e.kind(), "PC audio link: cannot listen");
                    }
                    error = Some(ipc::Msg::new(key));
                    next_bind = now + RETRY_EVERY;
                }
            }
        }
        serve(&to_run_rx, opened_tx.as_ref(), Instant::now() + TICK, &ctx.stop, &open_output);
        let (peers, events, open) = match receiver().as_ref() {
            Some(r) => (r.peers(), r.take_pairing_events(), r.pairing().map(|c| c.until)),
            None => (Vec::new(), Vec::new(), None),
        };
        for e in events {
            let mut keep = |p: &lan_audio::Pairing| {
                let stored = match shared.keep(p) {
                    Ok(entry) => {
                        let (owner, keys) = (shared.owner(), shared.clone());
                        let id = p.peer_id;
                        // The settings' list on a thread of its own: a
                        // settings change may be waiting for this run to end
                        let spawned = std::thread::Builder::new().name("pc-link-store".into()).spawn(move || {
                            if let Some(owner) = owner {
                                owner.update(&mut |s| {
                                    s.paired.retain(|q| !q.id.eq_ignore_ascii_case(&entry.id));
                                    // Forgotten meanwhile: not listed again
                                    if keys.has_key(&id) {
                                        s.paired.push(entry.clone());
                                    }
                                });
                            }
                        });
                        if spawned.is_err() {
                            shared.unkeep(&p.peer_id);
                        }
                        spawned.is_ok()
                    }
                    Err(e) => {
                        tracing::warn!("PC audio link: the key cannot be stored ({})", e.kind());
                        false
                    }
                };
                // Not kept: the receiver, which took it at once, no longer
                // accepts it
                if !stored && let Some(r) = receiver().as_ref() {
                    r.set_pairings(pairings.clone());
                }
                stored
            };
            if let Some(p) = watch.event(e, &mut keep) {
                shared.set_progress(Some(p));
            }
        }
        shared.mic.set_wanted(peers.iter().any(|p| p.wants_mic));
        let mut state = receive_state(&peers, playing.get(), Origin::PcLink.in_use(), error.clone());
        state.pairing = watch.shown(open);
        ctx.publish(state);
    }
    shared.mic.set_wanted(false);
    shared.mic.set_feed(None);
    // The handler hands its channels back as it goes
    drop(opened_tx);
    let r = receiver().take();
    drop(r);
    drain(&to_run_rx);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    fn me(n: u8) -> lan_audio::Identity {
        lan_audio::Identity { id: [n; 16], name: format!("PC {n}") }
    }

    fn pairing(n: u8) -> lan_audio::Pairing {
        lan_audio::Pairing { peer_id: [n; 16], name: format!("PC {n}"), key: [n; 32] }
    }

    fn temp_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("bluecaster-pc-link-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn the_settings_give_the_run() {
        let d = temp_dir("settings-run");
        let mut keys = KeyStore::load(&d.join("keys.txt"));
        keys.insert([2; 16], &[9; 32]).unwrap();
        let mut s = Settings { debug_mode: true, ..Settings::default() };
        s.dev_features.pc_link = true;
        assert_eq!(Config::from_settings(&s, me(1), &keys), None);
        s.pc_link.role = "send".into();
        s.pc_link.host = " pc2 ".into();
        s.pc_link.mic = true;
        s.pc_link.mic_output = " {cable} ".into();
        let Some(Config::Send { host, port, source, pairing, mic, .. }) = Config::from_settings(&s, me(1), &keys)
        else {
            panic!("not send")
        };
        assert_eq!((host.as_str(), port, source), ("pc2", ipc::PC_LINK_PORT, SendSource::Loopback));
        assert_eq!(pairing, None, "nothing chosen to send to");
        assert_eq!(mic, MicConfig { on: true, output: "{cable}".into(), file: false });
        // A file path in the settings is never a file to write
        s.pc_link.mic_output = r"C:\Windows\x.wav".into();
        let Some(Config::Send { mic, .. }) = Config::from_settings(&s, me(1), &keys) else { panic!() };
        assert!(!mic.file);
        s.pc_link.mic_output = " {cable} ".into();
        // Listed and with a key: sent to (the listing in capitals too)
        let listed = ipc::PcLinkPaired { id: lan_audio::id_to_hex(&[2; 16]).to_uppercase(), name: "Den".into() };
        s.pc_link.paired = vec![listed];
        s.pc_link.send_to = lan_audio::id_to_hex(&[2; 16]);
        let Some(Config::Send { pairing: Some(p), .. }) = Config::from_settings(&s, me(1), &keys) else { panic!() };
        assert_eq!((p.peer_id, p.name.as_str(), p.key), ([2; 16], "Den", [9; 32]));
        // Listed without a key: not paired
        s.pc_link.send_to = lan_audio::id_to_hex(&[3; 16]);
        s.pc_link.paired.push(ipc::PcLinkPaired { id: s.pc_link.send_to.clone(), name: "Old".into() });
        assert!(matches!(Config::from_settings(&s, me(1), &keys), Some(Config::Send { pairing: None, .. })));
        s.pc_link.role = "receive".into();
        s.pc_link.port = 50_000;
        let Some(Config::Receive { port: 50_000, pairings, .. }) = Config::from_settings(&s, me(1), &keys) else {
            panic!()
        };
        assert_eq!(pairings.iter().map(|p| p.peer_id).collect::<Vec<_>>(), [[2; 16]]);
        s.debug_mode = false;
        assert_eq!(Config::from_settings(&s, me(1), &keys), None);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn only_the_role_address_port_identity_or_pairing_restart_a_run() {
        let send = |host: &str, port, pairing, mic: bool, output: &str| Config::Send {
            host: host.into(),
            port,
            source: SendSource::Loopback,
            me: me(1),
            pairing,
            mic: MicConfig { on: mic, output: output.into(), file: false },
        };
        let a = send("pc2", 1, Some(pairing(2)), false, "");
        assert!(!a.restarts(&send("pc2", 1, Some(pairing(2)), true, "{cable}")), "the microphone is taken live");
        assert!(a.restarts(&send("pc3", 1, Some(pairing(2)), false, "")));
        assert!(a.restarts(&send("pc2", 2, Some(pairing(2)), false, "")));
        assert!(a.restarts(&send("pc2", 1, Some(pairing(3)), false, "")), "another PC sent to");
        assert!(a.restarts(&send("pc2", 1, None, false, "")), "forgotten");
        let mut repaired = pairing(2);
        repaired.key = [7; 32];
        assert!(a.restarts(&send("pc2", 1, Some(repaired), false, "")), "paired again: a new key");
        let r = |port, id, pairings| Config::Receive { port, me: me(id), pairings };
        let b = r(5, 1, vec![]);
        assert!(!b.restarts(&r(5, 1, vec![pairing(2), pairing(3)])), "the paired PCs are taken live");
        assert!(b.restarts(&r(6, 1, vec![])));
        assert!(b.restarts(&r(5, 4, vec![])));
        assert!(a.restarts(&b) && b.restarts(&a));
    }

    #[test]
    fn a_new_list_of_paired_pcs_keeps_the_receiver_and_another_port_does_not() {
        let (tx, _rx) = mpsc::channel();
        let link = PcLink::default();
        let wait_port = |link: &PcLink| {
            let until = Instant::now() + Duration::from_secs(5);
            loop {
                if let Some(p) = link.local_port() {
                    return p;
                }
                assert!(Instant::now() < until, "not bound");
                std::thread::sleep(Duration::from_millis(10));
            }
        };
        link.apply(Some(Config::Receive { port: 0, me: me(1), pairings: vec![] }), &tx);
        let port = wait_port(&link);
        let thread = |l: &PcLink| l.run.lock().unwrap().as_ref().map(|r| r.thread.as_ref().unwrap().thread().id());
        let first = thread(&link);
        link.apply(Some(Config::Receive { port: 0, me: me(1), pairings: vec![pairing(2)] }), &tx);
        assert_eq!((link.local_port(), thread(&link)), (Some(port), first), "the same run");
        assert_eq!(link.run.lock().unwrap().as_ref().unwrap().live.generation.load(Ordering::Acquire), 1);
        // Another identity: a new run
        link.apply(Some(Config::Receive { port: 0, me: me(3), pairings: vec![pairing(2)] }), &tx);
        assert_ne!(thread(&link), first);
        link.apply(None, &tx);
        assert!(link.status().is_none());
    }

    #[test]
    fn addresses_resolve() {
        assert_eq!(resolve("127.0.0.1", 51_210), Some("127.0.0.1:51210".parse().unwrap()));
        assert_eq!(resolve(" 10.0.0.2:4000 ", 51_210), Some("10.0.0.2:4000".parse().unwrap()));
        assert_eq!(resolve("[::1]", 51_210), Some("[::1]:51210".parse().unwrap()));
        assert_eq!(resolve("::1", 51_210), Some("[::1]:51210".parse().unwrap()));
        assert_eq!(resolve("127.0.0.1", 0), None);
        assert_eq!(resolve("no such host.invalid", 51_210), None);
    }

    #[test]
    fn the_send_state_maps_the_counters() {
        let stats = SenderStats { answered: true, packets: 900, lost: 3, ..SenderStats::default() };
        let s = send_state(Some(stats), None);
        assert_eq!((s.role.as_str(), s.answered, s.packets, s.lost, s.error), ("send", true, 900, 3, None));
        assert!(s.peers.is_empty() && !s.direct && !s.connected);
        let s = send_state(Some(SenderStats { unsupported_format: true, ..stats }), None);
        assert_eq!(s.error.map(|m| m.key), Some("error.pc_link_no_capture".to_string()));
        let s = send_state(None, error("error.pc_link_unresolved"));
        assert_eq!((s.packets, s.error.map(|m| m.key)), (0, Some("error.pc_link_unresolved".to_string())));
        // Connected while it answers; the microphone's counters
        let mic = SenderStats {
            connected: true,
            mic_arriving: true,
            mic_packets: 200,
            mic_lost: 2,
            ..SenderStats::default()
        };
        let s = send_state(Some(SenderStats { answered: true, ..mic }), None);
        assert!(s.connected && s.mic_arriving);
        assert_eq!((s.mic_packets, s.mic_lost), (200, 2));
        assert!(!send_state(Some(mic), None).connected, "a session that no longer answers");
    }

    #[test]
    fn the_receive_state_lists_the_senders_in_slot_order() {
        let peer = |slot, name: &str, packets| PeerInfo {
            slot,
            id: [slot as u8; 16],
            name: name.into(),
            rate: 48_000,
            packets,
            lost: 1,
            ..PeerInfo::default()
        };
        let mut peers = [peer(2, "C", 30), peer(0, "A", 10), peer(1, "", 20)];
        peers[0].wants_mic = true;
        peers[0].mic_packets = 5;
        peers[1].wants_mic = true;
        let s = receive_state(&peers, [true, false, true, false], true, None);
        assert_eq!(s.role, "receive");
        assert!(s.direct);
        let got: Vec<(&str, u64, u64, bool, bool)> =
            s.peers.iter().map(|p| (p.name.as_str(), p.packets, p.lost, p.playing, p.mic)).collect();
        assert_eq!(got, [("A", 10, 1, true, false), ("", 20, 1, false, false), ("C", 30, 1, true, true)]);
        assert_eq!(s.peers[2].id, lan_audio::id_to_hex(&[2; 16]));
        let s = receive_state(&[], [false; MAX_PEERS], false, error("error.pc_link_port_in_use"));
        assert_eq!(s.error.map(|m| m.key), Some("error.pc_link_port_in_use".to_string()));
    }

    #[test]
    fn pairing_events_become_the_progress_and_the_code_its_failures() {
        let mut w = PairingWatch::default();
        let first = Instant::now() + Duration::from_secs(90);
        let mut kept = Vec::new();
        let mut keep = |p: &lan_audio::Pairing| {
            kept.push(p.peer_id);
            p.peer_id != [5; 16]
        };
        assert_eq!(w.shown(None), None);
        let shown = w.shown(Some(first)).unwrap();
        assert_eq!(shown.failures, 0);
        assert!((89..=90).contains(&shown.seconds_left), "{}", shown.seconds_left);
        assert_eq!(w.event(PairingEvent::WrongCode { failures: 2 }, &mut keep), None);
        assert_eq!(w.shown(Some(first)).unwrap().failures, 2);
        // A new code (its own deadline) starts counting again
        assert_eq!(w.shown(Some(first + Duration::from_millis(1))).unwrap().failures, 0);
        let p = w.event(PairingEvent::Closed(PairingClosed::TooManyAttempts), &mut keep).unwrap();
        assert_eq!((p.status.as_str(), p.error.unwrap().key.as_str()), ("failed", "error.pc_link_pairing_attempts"));
        let p = w.event(PairingEvent::Closed(PairingClosed::Expired), &mut keep).unwrap();
        assert_eq!(p.error.unwrap().key, "error.pc_link_pairing_timed_out");
        assert_eq!(w.event(PairingEvent::Closed(PairingClosed::Cancelled), &mut keep), None);
        assert_eq!(w.event(PairingEvent::Closed(PairingClosed::Paired), &mut keep), None);
        let p = w.event(PairingEvent::Paired(pairing(4)), &mut keep).unwrap();
        assert_eq!(
            (p.id, p.name.as_str(), p.status.as_str(), p.error),
            (lan_audio::id_to_hex(&[4; 16]), "PC 4", "paired", None)
        );
        // Its key could not be kept: not paired after all
        let p = w.event(PairingEvent::Paired(pairing(5)), &mut keep).unwrap();
        assert_eq!((p.status.as_str(), p.error.unwrap().key.as_str()), ("failed", "ipc.error.failed"));
        assert_eq!(kept, [[4; 16], [5; 16]]);
    }

    #[test]
    fn pairing_failures_have_their_codes_and_messages() {
        let all = [
            (PairFailure::Pair(PairError::BadCode), "pc_link.bad_code", "error.pc_link_bad_code"),
            (PairFailure::Pair(PairError::WrongCode), "pc_link.wrong_code", "error.pc_link_wrong_code"),
            (PairFailure::Pair(PairError::Closed), "pc_link.pairing_closed", "error.pc_link_pairing_closed"),
            (PairFailure::Pair(PairError::Busy), "pc_link.busy", "error.pc_link_busy"),
            (PairFailure::Running, "pc_link.busy", "error.pc_link_busy"),
            (PairFailure::Pair(PairError::NoAnswer), "pc_link.no_answer", "error.pc_link_no_answer"),
            (PairFailure::Pair(PairError::Mismatch), "pc_link.mismatch", "error.pc_link_mismatch"),
            (PairFailure::NotFound, "pc_link.not_found", "error.pc_link_not_found"),
        ];
        for (f, code, key) in all {
            assert_eq!(f.codes(), (code, key), "{f:?}");
        }
        // Checked before anything goes out
        let link = PcLink::default();
        let id = lan_audio::id_to_hex(&[5; 16]);
        assert_eq!(link.pair(&id, "12345", None, 1), Err(PairFailure::Pair(PairError::BadCode)));
        assert_eq!(link.pair(&id, "12a456", None, 1), Err(PairFailure::Pair(PairError::BadCode)));
        assert_eq!(link.pair("nonsense", "123456", None, 1), Err(PairFailure::NotFound));
        link.shared.pairing.store(true, Ordering::Release);
        assert_eq!(link.pair(&id, "123456", None, 1), Err(PairFailure::Running));
        // Not receiving: no pairing to open
        assert_eq!(link.pairing_open(), Err(NOT_RECEIVING));
        link.pairing_close();
    }

    /// Counts what it was given
    struct FakeOutput {
        pushed: Arc<AtomicUsize>,
        gone: Arc<AtomicBool>,
        closed: Arc<AtomicUsize>,
    }

    impl Output for FakeOutput {
        fn push(&mut self, bytes: &[u8]) -> bool {
            self.pushed.fetch_add(bytes.len() / 4, Ordering::Relaxed);
            true
        }
        fn gone(&self) -> bool {
            self.gone.load(Ordering::Relaxed)
        }
        fn close(self: Box<Self>) {
            self.closed.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// A stream reading it or not
    struct FakeFeed {
        reading: Arc<AtomicBool>,
        frames: Arc<AtomicUsize>,
        clears: Arc<AtomicUsize>,
    }

    impl Direct for FakeFeed {
        fn offer(&mut self, _rate: u32, pcm: &[i16]) -> bool {
            let reading = self.reading.load(Ordering::Relaxed);
            if reading {
                self.frames.fetch_add(pcm.len() / 2, Ordering::Relaxed);
            }
            reading
        }
        fn clear(&mut self) {
            self.clears.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// The run's side of the asks, played by the test
    struct Run {
        to_run: mpsc::Receiver<ToRun>,
        opened: mpsc::Sender<Opened>,
        pushed: [Arc<AtomicUsize>; MAX_PEERS],
        gone: [Arc<AtomicBool>; MAX_PEERS],
        closed: Arc<AtomicUsize>,
        /// Opens asked for so far, and their formats
        opens: usize,
        formats: Vec<(u32, u16)>,
    }

    impl Run {
        fn new(reopen: Duration) -> (Run, Asks) {
            let (to_run_tx, to_run) = mpsc::channel();
            let (opened, opened_rx) = mpsc::channel();
            let run = Run {
                to_run,
                opened,
                pushed: Default::default(),
                gone: Default::default(),
                closed: Arc::new(AtomicUsize::new(0)),
                opens: 0,
                formats: Vec::new(),
            };
            (run, Asks::new(to_run_tx, opened_rx, reopen))
        }

        /// Takes the asks without answering them; the opens asked
        fn unanswered(&mut self) -> usize {
            let mut n = 0;
            while let Ok(m) = self.to_run.try_recv() {
                match m {
                    ToRun::Open { .. } => n += 1,
                    ToRun::Close(out) => out.close(),
                }
            }
            self.opens += n;
            n
        }

        /// What the run would do with the asks: every channel opens
        fn serve(&mut self) {
            while let Ok(m) = self.to_run.try_recv() {
                match m {
                    ToRun::Open { slot, rate, channels } => {
                        self.opens += 1;
                        self.formats.push((rate, channels));
                        let out = FakeOutput {
                            pushed: self.pushed[slot].clone(),
                            gone: self.gone[slot].clone(),
                            closed: self.closed.clone(),
                        };
                        let output = Some(Box::new(out) as Box<dyn Output>);
                        self.opened.send(Opened { slot, rate, channels, output }).unwrap();
                    }
                    ToRun::Close(out) => out.close(),
                }
            }
        }

        fn closed(&self) -> usize {
            self.closed.load(Ordering::Relaxed)
        }

        fn pushed(&self, slot: usize) -> usize {
            self.pushed[slot].load(Ordering::Relaxed)
        }
    }

    /// The handler with the run's side played by the test
    struct Fixture {
        handler: Handler,
        run: Run,
        reading: Arc<AtomicBool>,
        direct_frames: Arc<AtomicUsize>,
        clears: Arc<AtomicUsize>,
        playing: Arc<Playing>,
        pcm: Vec<i16>,
    }

    impl Fixture {
        /// Opens again at once (the switching itself under test)
        fn new() -> Fixture {
            Fixture::with_reopen(Duration::ZERO)
        }

        fn with_reopen(reopen: Duration) -> Fixture {
            let (run, asks) = Run::new(reopen);
            let reading = Arc::new(AtomicBool::new(false));
            let direct_frames = Arc::new(AtomicUsize::new(0));
            let clears = Arc::new(AtomicUsize::new(0));
            let feed = FakeFeed { reading: reading.clone(), frames: direct_frames.clone(), clears: clears.clone() };
            let playing = Arc::new(Playing::default());
            Fixture {
                handler: Handler::new(Box::new(feed), asks, playing.clone()),
                run,
                reading,
                direct_frames,
                clears,
                playing,
                pcm: vec![100; 480],
            }
        }

        /// A packet of each sender, then the run's turn
        fn packet(&mut self, slots: &[usize]) {
            for &slot in slots {
                self.handler.audio(slot, 48_000, &self.pcm);
            }
            self.run.serve();
        }

        fn pushed(&self, slot: usize) -> usize {
            self.run.pushed(slot)
        }
    }

    #[test]
    fn each_sender_plays_on_its_own_output() {
        let mut f = Fixture::new();
        f.handler.joined(0, 48_000);
        f.handler.joined(1, 48_000);
        // The first packet asks for the channel, the next ones play
        f.packet(&[0, 1]);
        f.packet(&[0, 1]);
        f.packet(&[0, 1]);
        assert_eq!((f.pushed(0), f.pushed(1)), (480, 480));
        assert_eq!(f.playing.get(), [true, true, false, false]);
        assert_eq!(f.direct_frames.load(Ordering::Relaxed), 0);
        assert_eq!(f.run.formats, [(48_000, 2), (48_000, 2)]);
        f.handler.left(1);
        f.run.serve();
        assert_eq!(f.run.closed(), 1);
        assert_eq!(f.playing.get(), [true, false, false, false]);
    }

    #[test]
    fn a_stream_takes_the_first_sender_and_gives_it_back() {
        let mut f = Fixture::new();
        f.handler.joined(0, 48_000);
        f.handler.joined(1, 48_000);
        f.packet(&[0, 1]);
        f.packet(&[0, 1]);
        // A stream's source is the link: the first sender goes to it, its
        // output closes; the second keeps playing here
        f.reading.store(true, Ordering::Relaxed);
        f.packet(&[0, 1]);
        f.packet(&[0, 1]);
        assert_eq!(f.direct_frames.load(Ordering::Relaxed), 480);
        assert_eq!(f.run.closed(), 1);
        assert_eq!((f.pushed(0), f.pushed(1)), (240, 720));
        assert_eq!(f.playing.get(), [true, true, false, false]);
        // The stream ends: the first sender plays here again, the feed is
        // left clean
        f.reading.store(false, Ordering::Relaxed);
        f.packet(&[0]);
        f.packet(&[0]);
        assert_eq!(f.clears.load(Ordering::Relaxed), 1);
        assert_eq!(f.pushed(0), 480);
        assert_eq!(f.direct_frames.load(Ordering::Relaxed), 480);
    }

    #[test]
    fn the_direct_sender_leaving_hands_the_stream_to_the_next() {
        let mut f = Fixture::new();
        f.reading.store(true, Ordering::Relaxed);
        f.handler.joined(0, 48_000);
        f.handler.joined(1, 48_000);
        f.packet(&[0, 1]);
        f.packet(&[0, 1]);
        assert_eq!(f.direct_frames.load(Ordering::Relaxed), 480);
        assert_eq!(f.pushed(1), 240);
        f.handler.left(0);
        assert_eq!(f.clears.load(Ordering::Relaxed), 1);
        // Slot 1 is the first now: to the stream, its output closed
        f.packet(&[1]);
        assert_eq!(f.direct_frames.load(Ordering::Relaxed), 720);
        assert_eq!(f.run.closed(), 1);
        assert_eq!(f.playing.get(), [false, true, false, false]);
        // A sender in a lower slot again: it takes the stream, the feed
        // starts over and slot 1 asks for its output again
        f.handler.joined(0, 48_000);
        f.packet(&[0, 1]);
        f.packet(&[0, 1]);
        assert_eq!(f.clears.load(Ordering::Relaxed), 2);
        assert_eq!(f.pushed(1), 480);
    }

    #[test]
    fn a_lost_output_opens_again_after_a_second() {
        let mut f = Fixture::with_reopen(REOPEN_EVERY);
        f.handler.joined(0, 48_000);
        f.packet(&[0]);
        f.packet(&[0]);
        assert_eq!(f.pushed(0), 240);
        f.run.gone[0].store(true, Ordering::Relaxed);
        f.packet(&[0]);
        assert_eq!(f.run.closed(), 1);
        assert!(!f.playing.get()[0]);
        // Not before a second has passed
        f.run.gone[0].store(false, Ordering::Relaxed);
        f.packet(&[0]);
        assert_eq!((f.run.opens, f.pushed(0)), (1, 240));
    }

    #[test]
    fn a_channel_for_a_sender_that_left_is_closed_at_the_next_tick() {
        let mut f = Fixture::new();
        f.handler.joined(0, 48_000);
        f.handler.audio(0, 48_000, &f.pcm.clone());
        f.handler.left(0);
        // The run answers after the sender left; no packet follows
        f.run.serve();
        assert_eq!(f.run.closed(), 0);
        f.handler.tick();
        f.run.serve();
        assert_eq!(f.run.closed(), 1);
    }

    #[test]
    fn another_rate_opens_no_sooner_than_a_second_after_the_last_open() {
        let mut f = Fixture::with_reopen(REOPEN_EVERY);
        f.handler.joined(0, 48_000);
        f.packet(&[0]);
        f.packet(&[0]);
        f.handler.audio(0, 44_100, &f.pcm.clone());
        f.run.serve();
        assert_eq!((f.run.opens, f.run.closed()), (1, 1));
        assert!(!f.playing.get()[0]);
    }

    #[test]
    fn a_sender_restarting_on_every_packet_opens_little() {
        // A hostile sender: a new session (left, joined) and the other rate
        // on every packet, while a stream reads the feed and while not
        for reading in [false, true] {
            let mut f = Fixture::with_reopen(REOPEN_EVERY);
            f.reading.store(reading, Ordering::Relaxed);
            let started = Instant::now();
            // Nothing answered: never more than one open per slot asked
            for i in 0..10_000 {
                let rate = if i % 2 == 0 { 48_000 } else { 44_100 };
                f.handler.left(0);
                f.handler.joined(0, rate);
                f.handler.audio(0, rate, &f.pcm.clone());
                f.handler.audio(1, rate, &f.pcm.clone());
                assert!(f.run.unanswered() <= MAX_PEERS);
            }
            assert!(f.run.opens <= 2, "{} opens unanswered", f.run.opens);
            // Answered at once: one open per slot and second at most
            f.run.serve();
            for i in 0..10_000 {
                let rate = if i % 2 == 0 { 48_000 } else { 44_100 };
                f.handler.left(0);
                f.handler.joined(0, rate);
                f.handler.audio(0, rate, &f.pcm.clone());
                f.run.serve();
            }
            let secs = started.elapsed().as_secs() as usize;
            assert!(f.run.opens <= 2 * (secs + 2), "{} opens in {secs} s", f.run.opens);
            // The stream's feed: cleared once a second at most
            let clears = f.clears.load(Ordering::Relaxed);
            assert!(clears <= secs + 2, "{clears} clears in {secs} s");
        }
    }

    #[test]
    fn serving_sees_a_stop_and_its_deadline_whatever_is_queued() {
        let (tx, rx) = mpsc::channel();
        for _ in 0..1000 {
            tx.send(ToRun::Open { slot: 0, rate: 48_000, channels: 2 }).unwrap();
        }
        let opened = std::cell::Cell::new(0);
        let slow = |_: u32, _: u16| -> Option<Box<dyn Output>> {
            opened.set(opened.get() + 1);
            std::thread::sleep(Duration::from_millis(2));
            None
        };
        let stop = AtomicBool::new(false);
        let started = Instant::now();
        serve(&rx, None, started + Duration::from_millis(20), &stop, &slow);
        assert!(started.elapsed() < Duration::from_millis(200));
        assert!(opened.get() < 100, "{}", opened.get());
        stop.store(true, Ordering::Release);
        let before = opened.get();
        serve(&rx, None, Instant::now() + Duration::from_secs(10), &stop, &slow);
        assert_eq!(opened.get(), before);
    }

    #[test]
    fn the_state_goes_out_on_changes_and_the_counters_once_a_second() {
        let (tx, rx) = mpsc::channel();
        let mut ctx = Ctx {
            stop: Arc::new(AtomicBool::new(false)),
            report: Arc::new(Mutex::new(ipc::PcLinkState::default())),
            events: tx,
            last: None,
        };
        let peer = |packets| ipc::PcLinkPeer { name: "A".into(), packets, playing: true, ..Default::default() };
        let state = |packets, error| ipc::PcLinkState {
            role: "receive".into(),
            error,
            peers: vec![peer(packets)],
            mic_packets: packets,
            ..ipc::PcLinkState::default()
        };
        ctx.publish(state(1, None));
        assert_eq!(rx.try_iter().count(), 1);
        // Counters only: not before a second has passed, but kept
        for n in 2..20 {
            ctx.publish(state(n, None));
        }
        assert_eq!(rx.try_iter().count(), 0);
        assert_eq!(ctx.report.lock().unwrap().peers[0].packets, 19);
        // A change of its own: at once
        ctx.publish(state(20, error("error.pc_link_socket")));
        assert_eq!(rx.try_iter().count(), 1);
        ctx.last = Some(Instant::now() - REPORT_EVERY);
        ctx.publish(state(21, error("error.pc_link_socket")));
        assert_eq!(rx.try_iter().count(), 1);
    }

    #[test]
    fn another_rate_gets_another_output() {
        let mut f = Fixture::new();
        f.handler.joined(0, 48_000);
        f.packet(&[0]);
        f.packet(&[0]);
        f.handler.audio(0, 44_100, &f.pcm.clone());
        f.run.serve();
        assert_eq!(f.run.closed(), 1);
        f.handler.audio(0, 44_100, &f.pcm.clone());
        assert_eq!(f.pushed(0), 480);
    }

    #[test]
    fn dropping_the_handler_hands_its_outputs_back() {
        let mut f = Fixture::new();
        f.reading.store(true, Ordering::Relaxed);
        f.handler.joined(0, 48_000);
        f.handler.joined(1, 48_000);
        f.packet(&[0, 1]);
        f.packet(&[0, 1]);
        let Fixture { handler, run, clears, .. } = f;
        drop(handler);
        assert!(matches!(run.to_run.try_recv(), Ok(ToRun::Close(_))));
        assert_eq!(clears.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn the_microphone_plays_on_one_output_opened_by_the_run() {
        let (mut run, asks) = Run::new(Duration::ZERO);
        let target = Arc::new(AtomicU32::new(0));
        let mut mic = MicPlayer::new(asks, target.clone());
        let pcm = [7i16; 80];
        mic.joined(16_000, 1);
        // The first packet asks, the run opens it mono at the microphone's rate
        mic.audio(16_000, 1, &pcm);
        assert_eq!(run.pushed(0), 0);
        run.serve();
        assert_eq!(run.formats, [(16_000, 1)]);
        mic.audio(16_000, 1, &pcm);
        mic.audio(16_000, 1, &pcm);
        // 80 mono frames are 40 "frames" of four bytes to the fake
        assert_eq!(run.pushed(0), 80);
        // Another format: the channel goes back, one of the new one is asked
        mic.left();
        mic.joined(32_000, 2);
        run.serve();
        assert_eq!(run.closed(), 1);
        mic.audio(32_000, 2, &[1; 320]);
        run.serve();
        assert_eq!(run.formats, [(16_000, 1), (32_000, 2)]);
        mic.audio(32_000, 2, &[1; 320]);
        assert_eq!(run.pushed(0), 80 + 160);
        // Another output chosen: handed back and opened there
        target.fetch_add(1, Ordering::AcqRel);
        mic.audio(32_000, 2, &[1; 320]);
        run.serve();
        assert_eq!((run.closed(), run.opens), (2, 3));
        // Gone: handed back, not opened again before the reopen time
        run.gone[0].store(true, Ordering::Relaxed);
        mic.audio(32_000, 2, &[1; 320]);
        run.serve();
        assert_eq!(run.closed(), 3);
        run.gone[0].store(false, Ordering::Relaxed);
        // The microphone stops: its channel goes back
        mic.audio(32_000, 2, &[1; 320]);
        run.serve();
        mic.left();
        run.serve();
        assert_eq!(run.closed(), 4);
        // An answer that comes after it left is handed back at the next tick
        mic.joined(16_000, 1);
        mic.audio(16_000, 1, &pcm);
        mic.left();
        run.serve();
        assert_eq!(run.closed(), 4);
        mic.tick();
        run.serve();
        assert_eq!(run.closed(), 5);
        // ... or when it is dropped
        mic.joined(16_000, 1);
        mic.audio(16_000, 1, &pcm);
        mic.left();
        run.serve();
        drop(mic);
        run.serve();
        assert_eq!(run.closed(), 6);
    }

    #[test]
    fn a_microphone_whose_output_does_not_open_is_asked_for_once_a_second() {
        let (run, asks) = Run::new(REOPEN_EVERY);
        let mut mic = MicPlayer::new(asks, Arc::new(AtomicU32::new(0)));
        mic.joined(16_000, 1);
        let mut opens = 0;
        for _ in 0..1000 {
            mic.audio(16_000, 1, &[0; 80]);
            while let Ok(m) = run.to_run.try_recv() {
                if let ToRun::Open { slot, rate, channels } = m {
                    opens += 1;
                    run.opened.send(Opened { slot, rate, channels, output: None }).unwrap();
                }
            }
        }
        assert_eq!(opens, 1);
    }

    #[test]
    fn the_remote_microphone_goes_nowhere_unless_asked_for() {
        let mic = RemoteMic::default();
        // No feed, not wanted: nothing happens (and nothing panics)
        mic.push(16_000, 1, &[1; 160]);
        mic.set_wanted(true);
        assert!(mic.wanted());
        mic.push(16_000, 1, &[1; 160]);
        mic.set_wanted(false);
        assert!(!mic.wanted());
    }
}

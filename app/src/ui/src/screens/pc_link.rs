//! Developer > Tools > PC audio link: one PC sends what it plays to another
//! PC on the local network, which plays it (Settings.pc_link; the core's
//! lan-audio). A choice of role: off, send or receive. The PCs pair once:
//!
//! - Receive: "Allow a new PC" opens pairing (pc_link.pairing_open). The
//!   code is only in that answer (the state every client reads has none),
//!   so this window keeps it (ui_model's HeldCode) and shows it large while
//!   the state says pairing is open, with the time left and the wrong codes
//!   so far, until a PC paired, the time is up or Cancel
//!   (pc_link.pairing_close). Open without a code here (another window
//!   opened it, or this one was reopened): that it is open, its time, and
//!   "Get a new code" (pc_link.pairing_open again replaces the code). How the
//!   last pairing ended shows under it. The paired PCs, each with Remove
//!   (pc_link.forget); the link's state: the PCs sending now, each with its
//!   figures and whether it uses the headphones' microphone.
//! - Send: the paired PC sent to (a choice with more than one), the port,
//!   the microphone (a switch and the output it plays into, by the name apps
//!   record it under), the link's state; the paired PCs with Remove; the
//!   receiving PCs on the network (pc_link.scan), each that is not paired
//!   with Pair, which opens a code field under it (pc_link.pair: progress
//!   and failure in place, so a wrong code can be typed again); the address
//!   typed instead of searching (scanned too, and used to connect).
//!
//! The paired PCs are the core's: the screen only calls the methods. The
//! other settings are saved as they change (the address and the port when
//! their field is left or Enter is pressed).

use gpui_kit::TestSupportExt as _;
use gpui_kit::component::Disableable as _;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, AppContext as _, AsyncApp, ClickEvent, Context, Div, Entity, Focusable as _, FontWeight,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString, Styled as _, Subscription,
    WeakEntity, Window, div, px,
};
use ipc::{AudioDevice, Method, PC_LINK_PORT, PcLinkFound, PcLinkPaired, PcLinkPairingCode, PcLinkState, Settings};
use ui_model::i18n::t;
use ui_model::t;
use ui_model::view::pc_link::{
    HeldCode, Progress, ROLES, code_typing, commit_code, commit_host, commit_port, error_text, found, found_name,
    found_status, mic_error_text, mic_output_choices, mic_status, paired_name, pairing_lines, peer_name, peer_status,
    progress, receive_status, request_error_text, role, role_key, send_status, send_to_choices, send_to_value,
};

use crate::app::{self, NoticeKind};
use crate::core::Core;
use crate::theme::{self, ActivePalette as _};
use crate::ui::{self, BannerKind, ButtonKind, Choice};

/// The code's size on the receiving PC: readable from across a desk
const CODE_SIZE: f32 = 44.;

pub struct PcLink {
    core: Entity<Core>,
    /// The receiving PC's address, typed instead of searching (send)
    host: Entity<InputState>,
    /// The port (send and receive)
    port: Entity<InputState>,
    /// The code of the PC being paired with (send)
    code: Entity<InputState>,
    /// Windows' outputs, for the microphone (send)
    outputs: Vec<AudioDevice>,
    audio_key: String,
    /// A search runs (pc_link.scan)
    scanning: bool,
    /// The last search's answer; None before the first one
    scanned: Option<Vec<PcLinkFound>>,
    /// The PC whose code field is open
    pairing_with: Option<PcLinkFound>,
    /// pc_link.pair runs
    pair_busy: bool,
    /// Why the last pc_link.pair failed (or the code typed is none)
    pair_error: Option<String>,
    /// Another request runs (forget, open or close pairing)
    busy: bool,
    /// The pairing code this window opened pairing with (receive): kept
    /// here only, never saved or logged
    held: HeldCode,
    _subs: Vec<Subscription>,
}

/// A sending PC as its line shows it
#[derive(Debug, Clone, PartialEq, Eq)]
struct PeerLine {
    name: String,
    status: String,
    /// It uses the headphones' microphone
    mic: Option<String>,
    counts: String,
}

impl PcLink {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> PcLink {
        let core = app::core(cx);
        let saved = core.read(cx).snap().map(|s| s.settings.pc_link.clone()).unwrap_or_default();
        let host = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(saved.host)
                .placeholder(t("ui.dev.pc_link_host_placeholder"))
                .validate(|s, _| s.chars().count() <= 253)
        });
        let port = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(saved.port.to_string())
                .placeholder(PC_LINK_PORT.to_string())
                .validate(|s, _| s.len() <= 5 && s.chars().all(|c| c.is_ascii_digit()))
        });
        let code = cx.new(|cx| InputState::new(window, cx).placeholder("000 000").validate(|s, _| code_typing(s)));
        let leaves = |ev: &InputEvent| matches!(ev, InputEvent::Blur | InputEvent::PressEnter { .. });
        let audio_key = ui::audio_devices_key(core.read(cx).snap());
        let subs = vec![
            cx.observe_in(&core, window, |this, core, window, cx| {
                this.sync_fields(window, cx);
                let pairing = core.read(cx).snap().and_then(|s| s.pc_link.as_ref()).and_then(|l| l.pairing.clone());
                this.held.follow(pairing.as_ref());
                let key = ui::audio_devices_key(core.read(cx).snap());
                if key != this.audio_key {
                    this.audio_key = key;
                    this.read_outputs(cx);
                }
                cx.notify();
            }),
            cx.subscribe_in(&host, window, move |this, _, ev: &InputEvent, window, cx| {
                if leaves(ev) {
                    this.commit_host(window, cx);
                }
            }),
            cx.subscribe_in(&port, window, move |this, _, ev: &InputEvent, window, cx| {
                if leaves(ev) {
                    this.commit_port(window, cx);
                }
            }),
            cx.subscribe(&code, |this, _, ev: &InputEvent, cx| match ev {
                InputEvent::PressEnter { .. } => this.pair(cx),
                InputEvent::Change => {
                    // A new code typed: the last failure no longer stands
                    if this.pair_error.take().is_some() {
                        cx.notify();
                    }
                }
                _ => {}
            }),
        ];
        let mut this = PcLink {
            core,
            host,
            port,
            code,
            outputs: Vec::new(),
            audio_key,
            scanning: false,
            scanned: None,
            pairing_with: None,
            pair_busy: false,
            pair_error: None,
            busy: false,
            held: HeldCode::default(),
            _subs: subs,
        };
        this.read_outputs(cx);
        this
    }

    fn settings(&self, cx: &App) -> Option<Settings> {
        self.core.read(cx).snap().map(|s| s.settings.clone())
    }

    fn state(&self, cx: &App) -> Option<PcLinkState> {
        self.core.read(cx).snap().and_then(|s| s.pc_link.clone())
    }

    fn read_outputs(&mut self, cx: &mut Context<Self>) {
        let task = app::request::<Vec<AudioDevice>>(Method::AudioDevices, cx);
        cx.spawn(async move |this: WeakEntity<PcLink>, cx: &mut AsyncApp| {
            if let Ok(list) = task.await {
                let _ = this.update(cx, |this, cx| {
                    this.outputs = list;
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// The fields not being edited show what is saved
    fn sync_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(s) = self.settings(cx) else { return };
        for (input, shown) in
            [(self.host.clone(), s.pc_link.host.clone()), (self.port.clone(), s.pc_link.port.to_string())]
        {
            let focused = input.read(cx).focus_handle(cx).is_focused(window);
            if !focused && input.read(cx).value().as_ref() != shown {
                input.update(cx, |i, cx| i.set_value(shown, window, cx));
            }
        }
    }

    fn set_role(&mut self, role: &'static str, cx: &mut Context<Self>) {
        self.held.clear();
        if self.settings(cx).is_some_and(|s| s.pc_link.role == role) {
            return;
        }
        app::save_settings(move |s| s.pc_link.role = role.to_owned(), cx);
    }

    /// The address as typed, trimmed
    fn commit_host(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(s) = self.settings(cx) else { return };
        let host = commit_host(&self.host.read(cx).value());
        if self.host.read(cx).value().as_ref() != host {
            self.host.update(cx, |i, cx| i.set_value(host.clone(), window, cx));
        }
        if host != s.pc_link.host {
            app::save_settings(move |s| s.pc_link.host = host, cx);
        }
    }

    /// The port as typed when it is one (1..=65535, empty: the default);
    /// anything else shows the saved port again
    fn commit_port(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(s) = self.settings(cx) else { return };
        let port = commit_port(&self.port.read(cx).value()).unwrap_or(s.pc_link.port);
        self.port.update(cx, |i, cx| i.set_value(port.to_string(), window, cx));
        if port != s.pc_link.port {
            app::save_settings(move |s| s.pc_link.port = port, cx);
        }
    }

    fn set_send_to(&mut self, id: String, cx: &mut Context<Self>) {
        if id.is_empty() || self.settings(cx).is_some_and(|s| s.pc_link.send_to == id) {
            return;
        }
        app::save_settings(move |s| s.pc_link.send_to = id, cx);
    }

    fn set_mic(&mut self, on: bool, cx: &mut Context<Self>) {
        app::save_settings(move |s| s.pc_link.mic = on, cx);
    }

    fn set_mic_output(&mut self, id: String, cx: &mut Context<Self>) {
        if self.settings(cx).is_some_and(|s| s.pc_link.mic_output == id) {
            return;
        }
        app::save_settings(move |s| s.pc_link.mic_output = id, cx);
    }

    /// Asks the network for receiving PCs, and the address typed too
    fn scan(&mut self, cx: &mut Context<Self>) {
        if self.scanning {
            return;
        }
        let typed = self.settings(cx).map(|s| s.pc_link.host).unwrap_or_default();
        self.scanning = true;
        cx.notify();
        let task =
            app::request::<Vec<PcLinkFound>>(Method::PcLinkScan { host: (!typed.is_empty()).then_some(typed) }, cx);
        cx.spawn(async move |this: WeakEntity<PcLink>, cx: &mut AsyncApp| {
            let answer = task.await;
            let _ = this.update(cx, |this, cx| {
                this.scanning = false;
                match answer {
                    Ok(list) => this.scanned = Some(list),
                    Err(e) => app::notify(request_error_text(&e), NoticeKind::Error, cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Opens the code field under a PC found
    fn start_pair(&mut self, pc: PcLinkFound, window: &mut Window, cx: &mut Context<Self>) {
        self.pairing_with = Some(pc);
        self.pair_error = None;
        self.code.update(cx, |i, cx| {
            i.set_value("", window, cx);
            i.focus(window, cx);
        });
        cx.notify();
    }

    fn cancel_pair(&mut self, cx: &mut Context<Self>) {
        if self.pair_busy {
            return;
        }
        self.pairing_with = None;
        self.pair_error = None;
        cx.notify();
    }

    /// Pairs with the PC whose code field is open. A code that is not six
    /// digits is not sent. On success the field closes (the core adds the
    /// PC to the paired ones); a failure stays under the field for another
    /// try.
    fn pair(&mut self, cx: &mut Context<Self>) {
        let Some(pc) = self.pairing_with.clone() else { return };
        if self.pair_busy {
            return;
        }
        let Some(code) = commit_code(&self.code.read(cx).value()) else {
            self.pair_error = Some(t("error.pc_link_bad_code"));
            cx.notify();
            return;
        };
        self.pair_busy = true;
        self.pair_error = None;
        cx.notify();
        let host = (!pc.address.is_empty()).then(|| pc.address.clone());
        let task = app::request::<PcLinkPaired>(Method::PcLinkPair { id: pc.id.clone(), code, host }, cx);
        cx.spawn(async move |this: WeakEntity<PcLink>, cx: &mut AsyncApp| {
            let answer = task.await;
            let _ = this.update(cx, |this, cx| {
                this.pair_busy = false;
                match answer {
                    Ok(paired) => {
                        this.pairing_with = None;
                        let name = if paired.name.trim().is_empty() { found_name(&pc) } else { paired_name(&paired) };
                        app::notify(t!("ui.dev.pc_link_paired_with", name), NoticeKind::Info, cx);
                    }
                    Err(e) => this.pair_error = Some(request_error_text(&e)),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Receive: opens pairing (again: a new code replaces the open one); the
    /// code comes in the answer only
    fn open_pairing(&mut self, cx: &mut Context<Self>) {
        self.busy = true;
        cx.notify();
        let task = app::request::<PcLinkPairingCode>(Method::PcLinkPairingOpen, cx);
        cx.spawn(async move |this: WeakEntity<PcLink>, cx: &mut AsyncApp| {
            let answer = task.await;
            let _ = this.update(cx, |this, cx| {
                this.busy = false;
                match answer {
                    Ok(code) => this.held.set(&code),
                    Err(e) => app::notify(request_error_text(&e), NoticeKind::Error, cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Receive: closes pairing; the code goes at once
    fn close_pairing(&mut self, cx: &mut Context<Self>) {
        self.held.clear();
        self.call(Method::PcLinkPairingClose, cx);
    }

    /// A request of a button (remove, open or close pairing): a failure
    /// shows as a notice
    fn call(&mut self, method: Method, cx: &mut Context<Self>) {
        self.busy = true;
        cx.notify();
        let task = app::request::<serde_json::Value>(method, cx);
        cx.spawn(async move |this: WeakEntity<PcLink>, cx: &mut AsyncApp| {
            let answer = task.await;
            let _ = this.update(cx, |this, cx| {
                this.busy = false;
                if let Err(e) = answer {
                    app::notify(request_error_text(&e), NoticeKind::Error, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// The sending PCs' lines
    fn peer_lines(s: &PcLinkState) -> Vec<PeerLine> {
        s.peers
            .iter()
            .map(|p| PeerLine {
                name: peer_name(p),
                status: peer_status(p),
                mic: p.mic.then(|| t("ui.dev.pc_link_peer_mic")),
                counts: t!("ui.dev.pc_link_counts", p.packets, p.lost),
            })
            .collect()
    }

    /// A line of a list: a name, what is said of it, a button at the end
    fn item(name: String, notes: Vec<String>, button: Option<AnyElement>, cx: &App) -> Div {
        ui::setting_row(cx)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_baseline()
                    .gap_x(theme::S3)
                    .flex_1()
                    .min_w_0()
                    .child(div().min_w_0().truncate().font_weight(FontWeight::SEMIBOLD).child(name))
                    .children(notes.into_iter().map(|n| ui::hint(n, cx))),
            )
            .children(button.map(|b| div().flex_none().child(b)))
    }

    fn port_field(&self, cx: &App) -> Div {
        let input = Input::new(&self.port).aria_label(t("ui.dev.pc_link_port"));
        ui::field(
            t("ui.dev.pc_link_port"),
            Some(SharedString::from(t("ui.dev.pc_link_port_hint"))),
            None,
            div().w(px(140.)).child(input).id("pc-link-port").test_support(),
            cx,
        )
    }

    /// The link's state under the settings
    fn status(state: &PcLinkState, mic: bool, cx: &App) -> Vec<Div> {
        let line = |text: String| ui::setting_row(cx).child(div().child(ui::text(text)));
        let figure =
            |label: String, value: String| ui::setting_row(cx).child(div().child(label)).child(ui::mono(value));
        if state.role == "send" {
            let mut out = vec![line(send_status(state))];
            if !state.target_address.is_empty() {
                out.push(figure(t("ui.dev.pc_link_address"), state.target_address.clone()));
            }
            out.push(figure(t("quality.packets"), state.packets.to_string()));
            out.push(figure(t("receiver.row_loss"), state.lost.to_string()));
            if mic {
                out.push(
                    ui::setting_row(cx).child(div().child(t("ui.dev.pc_link_mic_status"))).child(
                        div()
                            .flex()
                            .items_baseline()
                            .gap_x(theme::S3)
                            .child(ui::hint(t!("ui.dev.pc_link_counts", state.mic_packets, state.mic_lost), cx))
                            .child(mic_status(state)),
                    ),
                );
            }
            return out;
        }
        let mut out = vec![line(receive_status(state))];
        out.extend(Self::peer_lines(state).into_iter().map(|p| {
            let notes = std::iter::once(p.status).chain(p.mic).collect();
            Self::item(p.name, notes, Some(ui::mono(p.counts).into_any_element()), cx)
        }));
        out
    }

    /// The paired PCs, each with Remove
    fn paired_section(
        &self,
        s: &Settings,
        actions: Option<AnyElement>,
        top: Vec<AnyElement>,
        cx: &mut Context<Self>,
    ) -> Div {
        let rows: Vec<Div> = s
            .pc_link
            .paired
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let id = p.id.clone();
                let id_of = SharedString::from(format!("pc-link-forget-{i}"));
                let remove = ui::button(id_of, t("ui.device.forget"), ButtonKind::Default)
                    .disabled(self.busy)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.call(Method::PcLinkForget { id: id.clone() }, cx);
                    }));
                Self::item(paired_name(p), Vec::new(), Some(remove.into_any_element()), cx)
            })
            .collect();
        let empty = rows.is_empty().then(|| ui::hint(t("ui.dev.pc_link_paired_none"), cx));
        ui::section(t("ui.dev.pc_link_paired_pcs"), actions, cx).children(top).children(empty).children(rows)
    }

    /// Receive: open pairing, its code while open, how the last one ended
    fn pairing_parts(&self, state: Option<&PcLinkState>, cx: &mut Context<Self>) -> (AnyElement, Vec<AnyElement>) {
        let p = *cx.palette();
        let open = state.and_then(|s| s.pairing.clone());
        let allow = ui::button("pc-link-allow", t("ui.dev.pc_link_allow"), ButtonKind::Strong)
            .disabled(self.busy || open.is_some() || state.is_none_or(|s| s.error.is_some()))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.open_pairing(cx)))
            .into_any_element();
        let mut top = Vec::new();
        if let Some(open) = open {
            let lines = pairing_lines(&open);
            // The code only in the window that opened pairing: elsewhere
            // (another window, this one reopened) a new code is one press away
            let head = match self.held.shown(Some(&open)) {
                Some(words) => div()
                    .flex()
                    .flex_col()
                    .gap(theme::S1)
                    .child(
                        ui::alert("pc-link-code-shown", words.clone(), false)
                            .font_family(theme::FONT_MONO)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(px(CODE_SIZE))
                            .child(words)
                            .test_support(),
                    )
                    .child(div().child(t("ui.dev.pc_link_code_hint"))),
                None => div().flex().flex_col().gap(theme::S1).child(
                    ui::alert("pc-link-open-no-code", t("ui.dev.pc_link_open_no_code"), false)
                        .child(t("ui.dev.pc_link_open_no_code"))
                        .test_support(),
                ),
            };
            let new_code = self.held.shown(Some(&open)).is_none().then(|| {
                ui::button("pc-link-new-code", t("ui.dev.pc_link_new_code"), ButtonKind::Strong)
                    .disabled(self.busy)
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.open_pairing(cx)))
            });
            top.push(
                ui::setting_row(cx)
                    .child(head.children(lines.into_iter().map(|l| ui::hint(l, cx))))
                    .child(
                        ui::inline().flex_none().children(new_code).child(
                            ui::button("pc-link-allow-close", t("modal.cancel"), ButtonKind::Default)
                                .disabled(self.busy)
                                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.close_pairing(cx))),
                        ),
                    )
                    .into_any_element(),
            );
        } else if let Some(done) = state.and_then(|s| s.pair_progress.as_ref()).and_then(progress) {
            let (text, color) = match done {
                Progress::Running(t) => (t, p.text_2),
                Progress::Paired(t) => (t, p.good_text),
                Progress::Failed(t) => (t, p.bad_text),
            };
            top.push(
                ui::alert("pc-link-progress", text.clone(), false)
                    .text_color(color)
                    .child(ui::text(text))
                    .test_support()
                    .into_any_element(),
            );
        }
        (allow, top)
    }

    /// What the search shows: whether one runs, the PCs found, the line
    /// above them (searching, or nothing found after a search)
    fn search_view(&self, state: Option<&PcLinkState>) -> (bool, Vec<PcLinkFound>, Option<String>) {
        let scanning = self.scanning || state.is_some_and(|s| s.scanning);
        let list: Vec<PcLinkFound> = found(state, self.scanned.as_deref()).to_vec();
        let line = if !list.is_empty() {
            None
        } else if scanning {
            Some(t("ui.dev.pc_link_searching"))
        } else if self.scanned.is_some() {
            Some(t("ui.dev.pc_link_found_none"))
        } else {
            None
        };
        (scanning, list, line)
    }

    /// Send: the receiving PCs a search found, Pair on each not paired with
    /// the code field under the one chosen, the address typed instead
    fn found_section(&self, state: Option<&PcLinkState>, cx: &mut Context<Self>) -> Div {
        let (scanning, list, line) = self.search_view(state);
        let search = ui::button("pc-link-search", t("ui.dev.pc_link_search"), ButtonKind::Default)
            .loading(scanning)
            .disabled(scanning)
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.scan(cx)))
            .into_any_element();
        let mut section =
            ui::section(t("ui.dev.pc_link_found"), Some(search), cx).children(line.map(|l| ui::hint(l, cx)));
        let progress_line = state.and_then(|s| s.pair_progress.as_ref());
        for (i, pc) in list.into_iter().enumerate() {
            let open = self.pairing_with.as_ref().is_some_and(|w| w.id == pc.id);
            let button = (!pc.paired && !open).then(|| {
                let chosen = pc.clone();
                ui::button(
                    SharedString::from(format!("pc-link-pair-{i}")),
                    t("ui.dev.pc_link_pair"),
                    ButtonKind::Default,
                )
                .disabled(self.pair_busy)
                .on_click(
                    cx.listener(move |this, _: &ClickEvent, window, cx| this.start_pair(chosen.clone(), window, cx)),
                )
                .into_any_element()
            });
            section = section.child(Self::item(found_name(&pc), vec![found_status(&pc)], button, cx));
            if !open {
                continue;
            }
            // The code field: progress while pc_link.pair runs, the failure after
            let running = self.pair_busy || progress_line.is_some_and(|g| g.id == pc.id && g.status == "pairing");
            let failure = self.pair_error.clone().or_else(|| {
                progress_line.filter(|g| g.id == pc.id && !self.pair_busy).and_then(progress).and_then(|g| match g {
                    Progress::Failed(why) => Some(why),
                    _ => None,
                })
            });
            let input = Input::new(&self.code).aria_label(t("ui.dev.pc_link_code")).disabled(self.pair_busy);
            let controls = ui::inline()
                .child(div().w(px(140.)).child(input).id("pc-link-code").test_support())
                .child(
                    ui::button("pc-link-pair-confirm", t("ui.dev.pc_link_pair"), ButtonKind::Strong)
                        .loading(self.pair_busy)
                        .disabled(self.pair_busy)
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.pair(cx))),
                )
                .child(
                    ui::button("pc-link-pair-cancel", t("modal.cancel"), ButtonKind::Default)
                        .disabled(self.pair_busy)
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.cancel_pair(cx))),
                )
                .when(running, |d| d.child(ui::hint(t("ui.dev.pc_link_pairing"), cx)));
            section = section.child(
                ui::field_stacked(
                    t!("ui.dev.pc_link_enter_code", found_name(&pc)),
                    None,
                    failure.filter(|_| !running).map(SharedString::from),
                    controls,
                    cx,
                )
                .pl(theme::S4)
                .pb(theme::S2),
            );
        }
        let input = Input::new(&self.host).aria_label(t("ui.dev.pc_link_host"));
        let control = div().w(px(240.)).child(input).id("pc-link-host").test_support();
        section.child(ui::field(
            t("ui.dev.pc_link_host"),
            Some(SharedString::from(t("ui.dev.pc_link_host_hint"))),
            None,
            control,
            cx,
        ))
    }

    /// Send: the paired PC sent to (a choice with more than one), the
    /// microphone and the output it plays into
    fn send_settings(&self, s: &Settings, state: Option<&PcLinkState>, cx: &mut Context<Self>) -> Vec<Div> {
        let mut out = Vec::new();
        if let Some(choices) = send_to_choices(s) {
            let value = send_to_value(s);
            let choices = choices
                .into_iter()
                .map(|(v, l)| {
                    let none = v.is_empty();
                    Choice::new(v, l).disabled(none)
                })
                .collect();
            let select = ui::select(
                "pc-link-send-to",
                &value,
                choices,
                false,
                cx.listener(|this, id: &String, _, cx| this.set_send_to(id.clone(), cx)),
            );
            out.push(ui::field(t("ui.dev.pc_link_send_to"), None, None, select, cx));
        }
        let mic = s.pc_link.mic;
        out.push(ui::toggle(
            "pc-link-mic",
            t("ui.dev.pc_link_mic"),
            None,
            mic,
            false,
            cx.listener(|this, on: &bool, _, cx| this.set_mic(*on, cx)),
            cx,
        ));
        if mic {
            let chosen = s.pc_link.mic_output.clone();
            let choices = mic_output_choices(&self.outputs, &chosen, app::all_audio_devices(Some(s)))
                .into_iter()
                .map(|o| {
                    let mut c = Choice::new(o.value, o.label).disabled(o.disabled);
                    if let Some(g) = o.group {
                        c = c.group(g);
                    }
                    c
                })
                .collect();
            let select = ui::select(
                "pc-link-mic-output",
                &chosen,
                choices,
                false,
                cx.listener(|this, id: &String, _, cx| this.set_mic_output(id.clone(), cx)),
            );
            let error = state.and_then(mic_error_text).map(SharedString::from);
            out.push(ui::field(t("ui.mic_output"), None, error, select, cx));
        }
        out
    }
}

impl Render for PcLink {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let settings = self.settings(cx);
        let role = settings.as_ref().map_or("off", role);
        let state = self.state(cx).filter(|_| role != "off");
        let choices = ROLES.iter().map(|&r| Choice::new(r, t(role_key(r)))).collect();
        let pick = ui::segmented(
            "pc-link-role",
            &role,
            choices,
            cx.listener(|this, r: &&'static str, _, cx| this.set_role(r, cx)),
        );
        let mic = settings.as_ref().is_some_and(|s| s.pc_link.mic);
        let send = match (&settings, role) {
            (Some(s), "send") => self.send_settings(s, state.as_ref(), cx),
            _ => Vec::new(),
        };
        let port = (role != "off").then(|| self.port_field(cx));
        let status = state.as_ref().filter(|s| s.error.is_none()).map(|s| Self::status(s, mic, cx)).unwrap_or_default();
        let section = ui::section(t("ui.dev.pc_link"), None, cx)
            .child(div().flex().child(pick))
            .children(send)
            .children(port)
            .children(status);
        let more: Vec<Div> = match (&settings, role) {
            (Some(s), "send") => {
                vec![self.paired_section(s, None, Vec::new(), cx), self.found_section(state.as_ref(), cx)]
            }
            (Some(s), "receive") => {
                let (allow, top) = self.pairing_parts(state.as_ref(), cx);
                vec![self.paired_section(s, Some(allow), top, cx)]
            }
            _ => Vec::new(),
        };
        let error = state
            .as_ref()
            .and_then(error_text)
            .map(|e| ui::banner(BannerKind::Error, Some(e.into()), None, None, None, cx));
        div()
            .flex()
            .flex_col()
            .gap(theme::S4)
            .child(ui::hint(t("ui.dev.pc_link_hint"), cx))
            .children(error)
            .child(section)
            .children(more)
    }
}

#[cfg(test)]
mod tests;

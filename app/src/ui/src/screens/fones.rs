//! Fones (QCY) screen: BLE control of QCY earbuds (ANC, modes, EQ, gestures,
//! wear detection, LDAC, multipoint, auto-off).

use std::time::{SystemTime, UNIX_EPOCH};

use gpui_kit::component::Disableable as _;
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, FontWeight, IntoElement, ParentElement as _, Render,
    Styled as _, Subscription, Window, div, px,
};
use ipc::Method;
use serde_json::{Value, json};
use ui_model::i18n::t;
use ui_model::t;

use crate::app::{self, NoticeKind, RouteName};
use crate::core::Core;
use crate::theme::{self, ActivePalette as _};
use crate::ui::dialog::{self, Question};
use crate::ui::{self, BannerKind, ButtonKind, Choice, IconName, icon};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FonesTab {
    Main,
    Eq,
    Settings,
}

const EQ_BANDS_HZ: [u32; 10] = [32, 64, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];
const EQ_GAIN_MIN: f32 = -6.0;
const EQ_GAIN_MAX: f32 = 6.0;

struct EqPreset {
    id: &'static str,
    gains: [f64; 10],
    master_gain: f64,
}

const EQ_PRESETS: &[EqPreset] = &[
    EqPreset { id: "default", gains: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0], master_gain: 0.0 },
    EqPreset { id: "spatial", gains: [1.0, 1.0, 0.0, -1.0, -1.5, 0.0, 1.5, 2.5, 3.0, 3.0], master_gain: 0.0 },
    EqPreset { id: "soft_stage", gains: [0.0, 0.5, 1.0, 0.5, 0.0, -0.5, -1.0, -0.5, 0.5, 1.0], master_gain: 0.0 },
    EqPreset { id: "pop", gains: [-1.0, 0.0, 1.5, 2.5, 2.0, 1.0, 0.0, 1.0, 1.5, 1.0], master_gain: 0.0 },
    EqPreset { id: "bass", gains: [6.0, 5.5, 4.0, 2.0, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0], master_gain: -3.0 },
    EqPreset { id: "rock", gains: [4.0, 3.0, 1.5, -0.5, -1.5, -1.0, 1.0, 2.5, 3.5, 3.5], master_gain: 0.0 },
    EqPreset { id: "mellow", gains: [1.0, 1.0, 0.5, 0.0, 0.0, -1.0, -2.0, -2.5, -2.0, -1.5], master_gain: 0.0 },
    EqPreset { id: "classical", gains: [2.5, 2.0, 1.0, 0.0, -0.5, -0.5, 0.0, 1.0, 2.0, 2.5], master_gain: 0.0 },
];

const NOISE_SCENES: &[&str] = &["adaptive", "indoor", "commuting", "noisy", "anti_wind"];
const GESTURE_ROWS: &[&str] = &["single_tap", "double_tap", "triple_tap", "long_press"];
const TOUCH_ACTIONS: &[&str] = &["none", "play_pause", "next", "prev", "vol_up", "vol_down", "anc", "voice", "game"];

fn match_preset(gains: &[f64; 10], master: f64) -> &'static str {
    for p in EQ_PRESETS {
        if (p.master_gain - master).abs() < 0.01 && p.gains.iter().zip(gains).all(|(a, b)| (a - b).abs() < 0.01) {
            return p.id;
        }
    }
    "custom"
}

fn freq_label(hz: u32) -> String {
    if hz >= 1000 { format!("{}k", hz / 1000) } else { hz.to_string() }
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

fn qcy_set(kind: &str) -> Method {
    Method::QcySet {
        kind: kind.to_owned(),
        enabled: None,
        value: None,
        minutes: None,
        eq: None,
        side: None,
        gesture: None,
        action: None,
    }
}

pub struct Fones {
    core: Entity<Core>,
    tab: FonesTab,
    busy: bool,
    eq_draft: [f64; 10],
    eq_master: f64,
    eq_last_synced: Option<u64>,
    eq_sliders: Vec<Entity<SliderState>>,
    _subs: Vec<Subscription>,
}

impl Fones {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let core = app::core(cx).clone();
        let initial_qcy = core.read(cx).store.qcy.clone();

        let mut this = Self {
            core: core.clone(),
            tab: FonesTab::Main,
            busy: false,
            eq_draft: [0.0; 10],
            eq_master: 0.0,
            eq_last_synced: None,
            eq_sliders: Vec::new(),
            _subs: Vec::new(),
        };

        if let Some(ref q) = initial_qcy {
            this.sync_eq_from_state(q);
        }
        this.rebuild_eq_sliders(window, cx);

        let sub = cx.observe(&core, |this, core, cx| {
            if let Some(q) = core.read(cx).store.qcy.clone() {
                let synced = q.get("synced_at").and_then(Value::as_u64);
                if synced != this.eq_last_synced {
                    this.sync_eq_from_state(&q);
                }
            }
            cx.notify();
        });
        this._subs.push(sub);

        if initial_qcy.is_none() {
            this.fetch(Method::QcyState, cx);
        }

        this
    }

    fn sync_eq_from_state(&mut self, q: &Value) {
        self.eq_last_synced = q.get("synced_at").and_then(Value::as_u64);
        if let Some(eq) = q.get("eq") {
            if let Some(arr) = eq.get("gains").and_then(Value::as_array) {
                for (i, v) in arr.iter().take(10).enumerate() {
                    if let Some(g) = v.as_f64() {
                        self.eq_draft[i] = g;
                    }
                }
            }
            if let Some(m) = eq.get("master_gain").and_then(Value::as_f64) {
                self.eq_master = m;
            }
        }
    }

    fn rebuild_eq_sliders(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.eq_sliders.clear();
        // Keep the core observer subscription (index 0) and drop old slider subs.
        self._subs.truncate(1);
        for (i, &g) in self.eq_draft.iter().enumerate() {
            let slider = cx.new(|_| SliderState::new().min(EQ_GAIN_MIN).max(EQ_GAIN_MAX).step(0.5).default_value(g as f32));
            let sub = cx.subscribe(&slider, move |this: &mut Self, _, ev: &SliderEvent, cx| {
                if let SliderEvent::Change(v) = ev {
                    let val = ((v.start() * 2.0).round() / 2.0) as f64;
                    if (this.eq_draft[i] - val).abs() > 0.01 {
                        this.eq_draft[i] = val;
                        cx.notify();
                    }
                }
            });
            self.eq_sliders.push(slider);
            self._subs.push(sub);
        }
    }

    fn fetch(&mut self, method: Method, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.busy = true;
        cx.notify();
        let task = self.core.read(cx).request::<Value>(method, cx);
        let core = self.core.clone();
        cx.spawn(async move |this, cx| {
            let res = task.await;
            let _ = cx.update(|cx| {
                match res {
                    Ok(val) => {
                        core.update(cx, |c, cx| {
                            c.store.qcy = Some(val.clone());
                            cx.notify();
                        });
                        let _ = this.update(cx, |this, cx| {
                            this.busy = false;
                            this.sync_eq_from_state(&val);
                            cx.notify();
                        });
                    }
                    Err(e) => {
                        let _ = this.update(cx, |this, cx| {
                            this.busy = false;
                            cx.notify();
                        });
                        app::notify(app::error_text(&e), NoticeKind::Error, cx);
                    }
                }
            });
        })
        .detach();
    }

    fn set_eq_preset(&mut self, gains: [f64; 10], master: f64, window: &mut Window, cx: &mut Context<Self>) {
        self.eq_draft = gains;
        self.eq_master = master;
        self.rebuild_eq_sliders(window, cx);
        cx.notify();
    }

    fn sync_text(&self, q: Option<&Value>) -> String {
        let Some(q) = q else { return t("fones.sync.never") };
        let Some(synced_at) = q.get("synced_at").and_then(Value::as_u64) else {
            return t("fones.sync.never");
        };
        let secs = now_ms().saturating_sub(synced_at) / 1000;
        let live = q.get("link").and_then(|l| l.get("state")).and_then(Value::as_str) == Some("connected");
        if !live {
            let mins = (secs / 60).max(1);
            return t!("fones.sync.last", mins);
        }
        if secs < 60 {
            t!("fones.sync.ago_s", secs)
        } else {
            let m = (secs / 60).max(1);
            t!("fones.sync.ago_min", m)
        }
    }

    fn render_write_banner(&self, q: &Value, cx: &App) -> Option<AnyElement> {
        let w = q.get("write")?;
        let status = w.get("status").and_then(Value::as_str)?;
        let setting = w.get("setting").and_then(Value::as_str).unwrap_or("");
        let setting_label = match setting {
            "noise_control" => t("fones.noise.title"),
            "game_mode" => t("fones.game"),
            "sleep_mode" => t("fones.sleep"),
            "wind_reduction" => t("fones.wind"),
            "wear_detection" => t("fones.wear"),
            "ldac" => t("fones.ldac"),
            "multipoint" => t("fones.multipoint"),
            "auto_off" => t("fones.auto_off"),
            "eq" => t("fones.eq.title"),
            "gesture" => t("fones.gestures.title"),
            _ => setting.to_owned(),
        };
        match status {
            "confirmed" => Some(
                ui::banner(
                    BannerKind::Good,
                    Some(format!("{setting_label}: {}", t("fones.write.confirmed")).into()),
                    None,
                    None,
                    None,
                    cx,
                )
                .into_any_element(),
            ),
            "failed" => {
                let reason = w.get("failure").and_then(Value::as_str).unwrap_or("");
                let msg = if reason.is_empty() {
                    t("fones.write.failed")
                } else {
                    format!("{}: {reason}", t("fones.write.failed"))
                };
                Some(ui::banner(BannerKind::Error, Some(format!("{setting_label}: {msg}").into()), None, None, None, cx).into_any_element())
            }
            _ => None,
        }
    }

    fn render_main(&self, q: &Value, cx: &mut Context<Self>) -> AnyElement {
        let link_state = q.get("link").and_then(|l| l.get("state")).and_then(Value::as_str).unwrap_or("none");
        let live = link_state == "connected" && !self.busy;
        let name = q.get("device_name").and_then(Value::as_str).unwrap_or("");
        let address = q.get("address").and_then(Value::as_str).unwrap_or("");
        let firmware = q.get("firmware").and_then(Value::as_str).unwrap_or("");
        let battery = q.get("battery");

        let bat_item = |label: String, key: &str| {
            let level = battery.and_then(|b| b.get(key)).and_then(|x| x.get("level")).and_then(Value::as_u64);
            let charging = battery.and_then(|b| b.get(key)).and_then(|x| x.get("charging")).and_then(Value::as_bool).unwrap_or(false);
            let text = match level {
                Some(pct) if charging => format!("{pct}% ⚡"),
                Some(pct) => format!("{pct}%"),
                None => "—".to_owned(),
            };
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(theme::S1)
                .px(theme::S3)
                .py(theme::S2)
                .rounded(theme::RADIUS)
                .bg(cx.palette().surface_2)
                .child(div().text_size(theme::FS_BODY).font_weight(FontWeight::SEMIBOLD).child(text))
                .child(div().text_size(theme::FS_SMALL).text_color(cx.palette().text_2).child(label))
        };

        let title = if name.is_empty() { t("fones.none") } else { name.to_owned() };
        let status_dot_color = if link_state == "connected" { cx.palette().good_text } else { cx.palette().text_3 };
        let status_label = if link_state == "connected" { t("fones.link.connected") } else { t("fones.link.disconnected") };

        let device_card = ui::card(cx)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(theme::S4)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(theme::S1)
                            .child(div().text_size(theme::FS_LARGE).font_weight(FontWeight::SEMIBOLD).child(title))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(theme::S2)
                                    .text_size(theme::FS_SMALL)
                                    .text_color(cx.palette().text_2)
                                    .child(div().size(px(8.)).rounded_full().bg(status_dot_color))
                                    .child(status_label)
                                    .when(!address.is_empty(), |d| d.child(format!("· {address}")))
                                    .when(!firmware.is_empty(), |d| d.child(format!("· Firmware {firmware}"))),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(theme::S2)
                            .child(bat_item(t("fones.battery.left"), "left"))
                            .child(bat_item(t("fones.battery.case"), "case"))
                            .child(bat_item(t("fones.battery.right"), "right")),
                    ),
            );

        let noise_mode = q.get("noise_mode").and_then(Value::as_str).unwrap_or("off").to_owned();
        let noise_scene = q.get("noise_scene").and_then(Value::as_str).unwrap_or("adaptive").to_owned();
        let wind_on = q.get("wind_reduction").and_then(Value::as_bool).unwrap_or(false);

        let mut noise_sec = ui::section(t("fones.noise.title"), None, cx).child(
            ui::field(
                t("fones.noise.title"),
                None,
                None,
                ui::segmented(
                    "qcy-noise-mode",
                    &noise_mode,
                    vec![
                        Choice::new("off".to_owned(), t("fones.noise.off")),
                        Choice::new("anc".to_owned(), t("fones.noise.anc")),
                        Choice::new("transparency".to_owned(), t("fones.noise.transparency")),
                    ],
                    cx.listener(move |this, v: &String, window, cx| {
                        let mode = v.clone();
                        let scene = noise_scene.clone();
                        if !live {
                            return;
                        }
                        if mode == "transparency" && wind_on {
                            let entity = cx.entity().clone();
                            let code = noise_code(&mode, &scene);
                            dialog::ask(
                                Question::new(t("fones.wind.conflict_title")).confirm(t("fones.wind.conflict_confirm")),
                                |_, _| div().child(t("fones.wind.conflict_body")).into_any_element(),
                                move |_, cx| {
                                    entity.update(cx, |this, cx| {
                                        let mut m = qcy_set("noise_control");
                                        if let Method::QcySet { value, .. } = &mut m {
                                            *value = Some(code);
                                        }
                                        this.fetch(m, cx);
                                    });
                                },
                                window,
                                cx,
                            );
                            return;
                        }
                        let mut m = qcy_set("noise_control");
                        if let Method::QcySet { value, .. } = &mut m {
                            *value = Some(noise_code(&mode, &scene));
                        }
                        this.fetch(m, cx);
                    }),
                ),
                cx,
            ),
        );

        let scene_choices: Vec<Choice<String>> = NOISE_SCENES
            .iter()
            .map(|sc| Choice::new((*sc).to_owned(), t(&format!("fones.scene.{sc}"))))
            .collect();
        let noise_scene_cur = q.get("noise_scene").and_then(Value::as_str).unwrap_or("adaptive").to_owned();
        noise_sec = noise_sec.child(ui::field(
            t("fones.scene.title"),
            None,
            None,
            ui::select(
                "qcy-noise-scene",
                &noise_scene_cur,
                scene_choices,
                !live || noise_mode != "anc",
                cx.listener(move |this, sc: &String, _, cx| {
                    let mut m = qcy_set("noise_control");
                    if let Method::QcySet { value, .. } = &mut m {
                        *value = Some(noise_code("anc", sc));
                    }
                    this.fetch(m, cx);
                }),
            ),
            cx,
        ));

        let game_mode = q.get("game_mode").and_then(Value::as_bool).unwrap_or(false);
        let sleep_mode = q.get("sleep_mode").and_then(Value::as_bool).unwrap_or(false);
        let anc_active = noise_mode == "anc";

        let modes_sec = ui::section(t("fones.modes.title"), None, cx)
            .child(ui::toggle(
                "qcy-game-mode",
                t("fones.game"),
                Some(t("fones.game.hint").into()),
                game_mode,
                !live,
                cx.listener(|this, v: &bool, _, cx| {
                    let mut m = qcy_set("game_mode");
                    if let Method::QcySet { enabled, .. } = &mut m {
                        *enabled = Some(*v);
                    }
                    this.fetch(m, cx);
                }),
                cx,
            ))
            .child(ui::toggle(
                "qcy-sleep-mode",
                t("fones.sleep"),
                Some(t("fones.sleep.hint").into()),
                sleep_mode,
                !live,
                cx.listener(|this, v: &bool, _, cx| {
                    let mut m = qcy_set("sleep_mode");
                    if let Method::QcySet { enabled, .. } = &mut m {
                        *enabled = Some(*v);
                    }
                    this.fetch(m, cx);
                }),
                cx,
            ))
            .child(ui::toggle(
                "qcy-wind-reduction",
                t("fones.wind"),
                Some(if anc_active { t("fones.wind.hint") } else { t("fones.wind.needs_anc") }.into()),
                wind_on,
                !live || !anc_active,
                cx.listener(|this, v: &bool, _, cx| {
                    let mut m = qcy_set("wind_reduction");
                    if let Method::QcySet { enabled, .. } = &mut m {
                        *enabled = Some(*v);
                    }
                    this.fetch(m, cx);
                }),
                cx,
            ));

        div().flex().flex_col().gap(theme::S3).child(device_card).child(noise_sec).child(modes_sec).into_any_element()
    }

    fn render_eq(&self, q: &Value, cx: &mut Context<Self>) -> AnyElement {
        let link_state = q.get("link").and_then(|l| l.get("state")).and_then(Value::as_str).unwrap_or("none");
        let live = link_state == "connected" && !self.busy;
        let current_preset = match_preset(&self.eq_draft, self.eq_master);

        let remote_eq = q.get("eq");
        let dirty = (0..10).any(|i| {
            let rg = remote_eq.and_then(|e| e.get("gains")).and_then(Value::as_array).and_then(|a| a.get(i)).and_then(Value::as_f64).unwrap_or(0.0);
            (rg - self.eq_draft[i]).abs() > 0.01
        }) || (remote_eq.and_then(|e| e.get("master_gain")).and_then(Value::as_f64).unwrap_or(0.0) - self.eq_master).abs() > 0.01;

        let actions = div()
            .flex()
            .items_center()
            .gap(theme::S2)
            .child(
                ui::button("qcy-eq-reset", t("fones.eq.reset"), ButtonKind::Default)
                    .icon(icon(IconName::ArrowReset))
                    .disabled(!live)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.set_eq_preset([0.0; 10], 0.0, window, cx);
                    })),
            )
            .child(
                ui::button("qcy-eq-apply", t("fones.eq.apply"), ButtonKind::Strong)
                    .disabled(!live || !dirty)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let preset = match_preset(&this.eq_draft, this.eq_master);
                        let mut m = qcy_set("eq");
                        if let Method::QcySet { eq, .. } = &mut m {
                            *eq = Some(json!({
                                "preset": preset,
                                "gains": this.eq_draft,
                                "master_gain": this.eq_master,
                            }));
                        }
                        this.fetch(m, cx);
                    })),
            )
            .into_any_element();

        let mut presets_row = div().flex().flex_wrap().gap(theme::S2);
        for p in EQ_PRESETS {
            let active = current_preset == p.id;
            let gains = p.gains;
            let master = p.master_gain;
            presets_row = presets_row.child(
                ui::button(format!("qcy-preset-{}", p.id), t(&format!("fones.eq.preset.{}", p.id)), if active { ButtonKind::Strong } else { ButtonKind::Default })
                    .disabled(!live)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.set_eq_preset(gains, master, window, cx);
                    })),
            );
        }
        if current_preset == "custom" {
            presets_row = presets_row.child(
                div()
                    .px(theme::S2)
                    .py(theme::S1)
                    .rounded(theme::RADIUS)
                    .bg(cx.palette().surface_2)
                    .text_size(theme::FS_SMALL)
                    .child(t("fones.eq.custom")),
            );
        }

        let mut bands = div().flex().flex_col().gap(theme::S2);
        for (i, &hz) in EQ_BANDS_HZ.iter().enumerate() {
            let g = self.eq_draft[i];
            let g_text = if g > 0.0 { format!("+{g:.1} dB") } else { format!("{g:.1} dB") };
            bands = bands.child(
                div()
                    .flex()
                    .items_center()
                    .gap(theme::S3)
                    .child(div().w(px(48.)).text_size(theme::FS_SMALL).text_color(cx.palette().text_2).child(format!("{} Hz", freq_label(hz))))
                    .child(div().flex_1().min_w_0().child(Slider::new(&self.eq_sliders[i]).disabled(!live).accessibility_label(format!("{} Hz", freq_label(hz)))))
                    .child(div().w(px(56.)).text_size(theme::FS_SMALL).font_family(theme::FONT_MONO).child(g_text)),
            );
        }

        let eq_sec = ui::section(t("fones.eq.title"), Some(actions), cx).child(presets_row).child(bands);

        let supported: Vec<&str> = q
            .get("supported_gestures")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        let action_choices: Vec<Choice<String>> = TOUCH_ACTIONS
            .iter()
            .map(|a| Choice::new((*a).to_owned(), t(&format!("fones.action.{a}"))))
            .collect();

        let mut gest_sec = ui::section(t("fones.gestures.title"), None, cx);
        for &g in GESTURE_ROWS {
            if !supported.contains(&g) {
                continue;
            }
            let left_val = q.get("gestures").and_then(|gs| gs.get("left")).and_then(|l| l.get(g)).and_then(Value::as_str).unwrap_or("none").to_owned();
            let right_val = q.get("gestures").and_then(|gs| gs.get("right")).and_then(|r| r.get(g)).and_then(Value::as_str).unwrap_or("none").to_owned();
            gest_sec = gest_sec.child(
                ui::setting_row(cx)
                    .child(div().flex_1().child(t(&format!("fones.gesture.{g}"))))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(theme::S2)
                            .child(div().text_size(theme::FS_SMALL).text_color(cx.palette().text_2).child(t("fones.gestures.left")))
                            .child(ui::select(
                                format!("qcy-g-l-{g}"),
                                &left_val,
                                action_choices.clone(),
                                !live,
                                cx.listener(move |this, act: &String, _, cx| {
                                    let mut m = qcy_set("gesture");
                                    if let Method::QcySet { side, gesture, action, .. } = &mut m {
                                        *side = Some("left".to_owned());
                                        *gesture = Some(g.to_owned());
                                        *action = Some(act.clone());
                                    }
                                    this.fetch(m, cx);
                                }),
                            ))
                            .child(div().text_size(theme::FS_SMALL).text_color(cx.palette().text_2).child(t("fones.gestures.right")))
                            .child(ui::select(
                                format!("qcy-g-r-{g}"),
                                &right_val,
                                action_choices.clone(),
                                !live,
                                cx.listener(move |this, act: &String, _, cx| {
                                    let mut m = qcy_set("gesture");
                                    if let Method::QcySet { side, gesture, action, .. } = &mut m {
                                        *side = Some("right".to_owned());
                                        *gesture = Some(g.to_owned());
                                        *action = Some(act.clone());
                                    }
                                    this.fetch(m, cx);
                                }),
                            )),
                    ),
            );
        }

        div().flex().flex_col().gap(theme::S3).child(eq_sec).child(gest_sec).into_any_element()
    }

    fn render_settings(&self, q: &Value, cx: &mut Context<Self>) -> AnyElement {
        let link_state = q.get("link").and_then(|l| l.get("state")).and_then(Value::as_str).unwrap_or("none");
        let live = link_state == "connected" && !self.busy;
        let wear = q.get("wear_detection").and_then(Value::as_bool).unwrap_or(false);
        let ldac = q.get("ldac").and_then(Value::as_bool).unwrap_or(false);
        let multipoint = q.get("multipoint").and_then(Value::as_bool).unwrap_or(false);
        let prompt_vol = q.get("prompt_volume").and_then(Value::as_u64).unwrap_or(0);
        let prompt_max = q.get("prompt_volume_max").and_then(Value::as_u64).unwrap_or(100).max(1);
        let auto_off = match q.get("auto_off").and_then(Value::as_u64) {
            Some(m) => m.to_string(),
            None => "null".to_owned(),
        };

        let auto_off_choices = vec![
            Choice::new("null".to_owned(), t("fones.auto_off.never")),
            Choice::new("5".to_owned(), t!("fones.auto_off.min", 5)),
            Choice::new("15".to_owned(), t!("fones.auto_off.min", 15)),
            Choice::new("30".to_owned(), t!("fones.auto_off.min", 30)),
            Choice::new("60".to_owned(), t!("fones.auto_off.min", 60)),
        ];

        ui::section(t("fones.tab.settings"), None, cx)
            .child(ui::toggle(
                "qcy-wear",
                t("fones.wear"),
                Some(t("fones.wear.hint").into()),
                wear,
                !live,
                cx.listener(|this, v: &bool, _, cx| {
                    let mut m = qcy_set("wear_detection");
                    if let Method::QcySet { enabled, .. } = &mut m {
                        *enabled = Some(*v);
                    }
                    this.fetch(m, cx);
                }),
                cx,
            ))
            .child(ui::toggle(
                "qcy-ldac",
                t("fones.ldac"),
                Some(t("fones.ldac.hint").into()),
                ldac,
                !live,
                cx.listener(|this, v: &bool, window, cx| {
                    let val = *v;
                    if val {
                        let mut m = qcy_set("ldac");
                        if let Method::QcySet { enabled, .. } = &mut m {
                            *enabled = Some(true);
                        }
                        this.fetch(m, cx);
                    } else {
                        let entity = cx.entity().clone();
                        dialog::ask(
                            Question::new(t("fones.ldac.off_title")).warn().confirm(t("fones.ldac.off_confirm")),
                            |_, _| div().child(t("fones.ldac.off_body")).into_any_element(),
                            move |_, cx| {
                                entity.update(cx, |this, cx| {
                                    let mut m = qcy_set("ldac");
                                    if let Method::QcySet { enabled, .. } = &mut m {
                                        *enabled = Some(false);
                                    }
                                    this.fetch(m, cx);
                                });
                            },
                            window,
                            cx,
                        );
                    }
                }),
                cx,
            ))
            .child(ui::toggle(
                "qcy-multipoint",
                t("fones.multipoint"),
                Some(t("fones.multipoint.hint").into()),
                multipoint,
                !live,
                cx.listener(|this, v: &bool, _, cx| {
                    let mut m = qcy_set("multipoint");
                    if let Method::QcySet { enabled, .. } = &mut m {
                        *enabled = Some(*v);
                    }
                    this.fetch(m, cx);
                }),
                cx,
            ))
            .child(
                ui::setting_row(cx)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .child(t("fones.prompt_volume"))
                            .child(ui::hint(t("fones.prompt_volume.readonly"), cx)),
                    )
                    .child(div().font_family(theme::FONT_MONO).child(format!("{}/{}", prompt_vol.min(prompt_max), prompt_max))),
            )
            .child(ui::field(
                t("fones.auto_off"),
                Some(t("fones.auto_off.hint").into()),
                None,
                ui::select(
                    "qcy-auto-off",
                    &auto_off,
                    auto_off_choices,
                    !live,
                    cx.listener(|this, v: &String, _, cx| {
                        let minutes = if v == "null" { None } else { v.parse::<u16>().ok() };
                        let mut m = qcy_set("auto_off");
                        if let Method::QcySet { minutes: min, .. } = &mut m {
                            *min = minutes;
                        }
                        this.fetch(m, cx);
                    }),
                ),
                cx,
            ))
            .into_any_element()
    }
}

fn noise_code(mode: &str, scene: &str) -> u8 {
    match mode {
        "anc" => match scene {
            "indoor" => 1,
            "commuting" => 2,
            "noisy" => 3,
            "anti_wind" => 4,
            _ => 5, // adaptive
        },
        "transparency" => 6,
        _ => 0,
    }
}

impl Render for Fones {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let qcy = self.core.read(cx).store.qcy.clone();
        let link_state = qcy.as_ref().and_then(|q| q.get("link")).and_then(|l| l.get("state")).and_then(Value::as_str).unwrap_or("none");
        let can_refresh = !self.busy && link_state != "connecting";

        let header_bar = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(theme::S3)
            .child(div().text_size(theme::FS_SMALL).text_color(cx.palette().text_2).child(self.sync_text(qcy.as_ref())))
            .child(
                ui::button("qcy-refresh", t("fones.refresh"), ButtonKind::Default)
                    .icon(icon(IconName::ArrowSync))
                    .loading(self.busy)
                    .disabled(!can_refresh)
                    .on_click(cx.listener(|this, _, _, cx| this.fetch(Method::QcyRefresh, cx))),
            )
            .child(div().text_size(theme::FS_SMALL).text_color(cx.palette().text_3).child(t("fones.refresh_hint")));

        let tabs = ui::tab_bar(
            "fones-tabs",
            &self.tab,
            vec![
                Choice::new(FonesTab::Main, t("fones.tab.main")),
                Choice::new(FonesTab::Eq, t("fones.tab.eq")),
                Choice::new(FonesTab::Settings, t("fones.tab.settings")),
            ],
            cx.listener(|this, tab: &FonesTab, _, cx| {
                this.tab = *tab;
                cx.notify();
            }),
        );

        let mut page = ui::page("fones", t("fones.title")).child(header_bar).child(tabs);

        if let Some(ref q) = qcy {
            if link_state == "unavailable" || link_state == "connecting" {
                let actions = div()
                    .flex()
                    .gap(theme::S2)
                    .child(
                        ui::button("qcy-retry", t("fones.unavailable.retry"), ButtonKind::Strong)
                            .loading(link_state == "connecting")
                            .disabled(self.busy || link_state == "connecting")
                            .on_click(cx.listener(|this, _, _, cx| this.fetch(Method::QcyReconnect, cx))),
                    )
                    .child(
                        ui::button("qcy-diag", t("fones.unavailable.diag"), ButtonKind::Default)
                            .on_click(|_, _, cx| app::navigate(RouteName::Diagnostics, cx)),
                    )
                    .into_any_element();
                page = page.child(ui::banner(
                    BannerKind::Warn,
                    Some(t("fones.unavailable.title").into()),
                    None,
                    Some(actions),
                    None,
                    cx,
                ));
            }
            if let Some(wb) = self.render_write_banner(q, cx) {
                page = page.child(wb);
            }
            let body = match self.tab {
                FonesTab::Main => self.render_main(q, cx),
                FonesTab::Eq => self.render_eq(q, cx),
                FonesTab::Settings => self.render_settings(q, cx),
            };
            page = page.child(body);
        } else {
            page = page.child(ui::banner(BannerKind::Info, Some(t("fones.sync.never").into()), None, None, None, cx));
        }

        page.into_any_element()
    }
}

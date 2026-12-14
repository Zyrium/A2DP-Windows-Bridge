//! The headset microphone's processing, in a dialog opened under its Input
//! Source: a switch over all of it (off keeps the values, greyed out), then
//! gain, noise suppression's strength, the noise gate's threshold and the
//! compressor's amount (each at its lowest: off). Kept in the device's profile; the running
//! microphone takes a change in place, nothing reconnects. A slider saves
//! when let go and shows what it holds until the profile has it. Nothing
//! hides (issue #86): while the microphone is Off the line and the controls
//! stay, disabled.
//!
//! Use: [`mic_processing_row`] in the Input Source section; it opens a dialog
//! with [`MicProcessingControls`]. The caller hands over how to read the
//! current processing (the dialog draws it again whenever the core changes)
//! and how to save one.

use std::rc::Rc;

use gpui_kit::component::slider::{Slider, SliderEvent, SliderState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, AppContext as _, AsyncApp, Context, ElementId, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    Subscription, Task, WeakEntity, Window, div,
};
use ipc::MicProcessing;
use ui_model::i18n::t;
use ui_model::view::mic_processing::{
    MIC_COMPRESSOR_RANGE, MIC_GAIN_RANGE, MIC_GATE_RANGE, MIC_SUPPRESSION_RANGE, MicSetting, compressor_text,
    gain_text, gate_shown, gate_text, mic_processing_on, slider_shown, sliders_disabled, suppression_text,
    with_setting,
};

use crate::app;
use crate::theme::{self, ActivePalette as _};
use crate::ui::{self, dialog};

/// The processing shown now and whether its controls are disabled (`off`:
/// the microphone is Off, or `busy`: a change is on its way); None when the
/// device is gone
pub type MicProcessingSource = Rc<dyn Fn(&App) -> Option<(MicProcessing, bool)>>;
/// Saves the processing -> true once saved
pub type MicProcessingSave = Rc<dyn Fn(MicProcessing, &mut App) -> Task<bool>>;
/// A call codec's own processing (always on): heard without it while
/// true, with it again on false (and when the dialog closes); nothing saved
pub type MicProcessingBypass = Rc<dyn Fn(bool, &mut App)>;

/// A line saying whether the processing is on, with the dialog behind it
/// (`off`: the microphone is Off, the line disabled); the caller draws the
/// hairline above it
pub fn mic_processing_row(
    id: impl Into<ElementId>,
    value: &MicProcessing,
    off: bool,
    source: MicProcessingSource,
    on_change: MicProcessingSave,
    cx: &App,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    processing_row(id, value, off, source, on_change, None, cx)
}

/// As [`mic_processing_row`] for a call codec's own processing: no on/off
/// switch (it is on), a Bypass instead
pub fn mic_processing_row_bypass(
    id: impl Into<ElementId>,
    value: &MicProcessing,
    off: bool,
    source: MicProcessingSource,
    on_change: MicProcessingSave,
    bypass: MicProcessingBypass,
    cx: &App,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    processing_row(id, value, off, source, on_change, Some(bypass), cx)
}

fn processing_row(
    id: impl Into<ElementId>,
    value: &MicProcessing,
    off: bool,
    source: MicProcessingSource,
    on_change: MicProcessingSave,
    bypass: Option<MicProcessingBypass>,
    cx: &App,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    ui::nav_line(
        id,
        t("ui.mic_processing"),
        t(if mic_processing_on(value) { "ui.state_on" } else { "ui.state_off" }),
        off,
        move |_, window, cx| {
            let (source, on_change, bypass) = (source.clone(), on_change.clone(), bypass.clone());
            let controls = cx.new(|cx| {
                let mut c = MicProcessingControls::new(source, on_change, window, cx);
                if let Some(b) = bypass {
                    c.set_bypass(b, cx);
                }
                c
            });
            dialog::ask(
                dialog::Question::new(t("ui.mic_processing")),
                move |_, _| controls.clone().into_any_element(),
                |_, _| {},
                window,
                cx,
            );
        },
        cx,
    )
}

/// The adjustments of the microphone in use for a device entry, in a
/// dialog (Home's microphone button, right click): while the microphone
/// runs with a call codec that has its own, those (with a Bypass), else the
/// device's
pub fn open_in_use(entry: &ui_model::profile::AudioEntry, window: &mut Window, cx: &mut App) {
    let key = entry.key.clone();
    let profile_of = move |cx: &App| -> Option<ipc::Profile> {
        let snap = app::core(cx).read(cx).snap()?;
        ui_model::profile::codecs_entries(snap).into_iter().find(|e| e.key == key)?.profile
    };
    let card = app::core(cx).read(cx).snap().and_then(|s| {
        let p = entry.profile.as_ref()?;
        let card = ui_model::le_presets::call_card(p, s.stream.voice.as_ref()?);
        ui_model::le_presets::CALL_CARDS.iter().copied().find(|k| *k == card)
    });
    let own = card.filter(|c| entry.profile.as_ref().is_some_and(|p| p.call_mic_processing.contains_key(*c)));
    let e = entry.clone();
    let save = move |edit: Box<dyn FnOnce(&mut ipc::Profile)>, cx: &mut App| {
        crate::screens::codecs::save_headset_mic(&e, edit, cx)
    };
    let (source, on_change, bypass, title): (
        MicProcessingSource,
        MicProcessingSave,
        Option<MicProcessingBypass>,
        String,
    ) = match own {
        Some(card) => {
            let p1 = profile_of.clone();
            let source: MicProcessingSource = Rc::new(move |cx: &App| {
                let p = p1(cx)?;
                Some((p.call_mic_processing.get(card).copied().unwrap_or(p.mic_processing), false))
            });
            let on_change: MicProcessingSave = Rc::new(move |v: MicProcessing, cx: &mut App| {
                save(
                    Box::new(move |p: &mut ipc::Profile| {
                        p.call_mic_processing.insert(card.to_owned(), v);
                    }),
                    cx,
                )
            });
            // Bypass: the microphone without them for now (nothing saved)
            let p2 = profile_of.clone();
            let bypass: MicProcessingBypass = Rc::new(move |on: bool, cx: &mut App| {
                let Some(p) = p2(cx) else { return };
                let processing = on.then_some(MicProcessing { enabled: false, ..p.mic_processing });
                app::request::<serde_json::Value>(ipc::Method::MicProcessingPreview { name: p.name, processing }, cx)
                    .detach();
            });
            // Whose they are: "Microphone processing · CVSD · While the microphone is on"
            let title = format!(
                "{} \u{b7} {} \u{b7} {}",
                t("ui.mic_processing"),
                t(&format!("codec.{card}")),
                t("ui.codecs.call_own")
            );
            (source, on_change, Some(bypass), title)
        }
        None => {
            let p1 = profile_of.clone();
            let source: MicProcessingSource = Rc::new(move |cx: &App| Some((p1(cx)?.mic_processing, false)));
            let on_change: MicProcessingSave = Rc::new(move |v: MicProcessing, cx: &mut App| {
                save(Box::new(move |p: &mut ipc::Profile| p.mic_processing = v), cx)
            });
            (source, on_change, None, t("ui.mic_processing"))
        }
    };
    let controls = cx.new(|cx| {
        let mut c = MicProcessingControls::new(source, on_change, window, cx);
        if let Some(b) = bypass {
            c.set_bypass(b, cx);
        }
        c
    });
    dialog::ask(dialog::Question::new(title), move |_, _| controls.clone().into_any_element(), |_, _| {}, window, cx);
}

/// One of the sliders: being dragged, then saved and not back from the core yet
struct MicSlider {
    state: Entity<SliderState>,
    held: Option<i32>,
    pending: Option<i32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Which {
    Gain,
    Suppression,
    Gate,
    Compressor,
}

impl Which {
    const ALL: [Which; 4] = [Which::Gain, Which::Suppression, Which::Gate, Which::Compressor];

    fn range(self) -> (i32, i32) {
        match self {
            Which::Gain => MIC_GAIN_RANGE,
            Which::Suppression => MIC_SUPPRESSION_RANGE,
            Which::Gate => MIC_GATE_RANGE,
            Which::Compressor => MIC_COMPRESSOR_RANGE,
        }
    }

    fn value(self, p: &MicProcessing) -> i32 {
        match self {
            Which::Gain => i32::from(p.gain_db),
            Which::Suppression => i32::from(p.suppression),
            Which::Gate => gate_shown(p),
            Which::Compressor => i32::from(p.compressor),
        }
    }

    fn setting(self, v: i32) -> MicSetting {
        match self {
            Which::Gain => MicSetting::Gain(v),
            Which::Suppression => MicSetting::Suppression(v),
            Which::Gate => MicSetting::Gate(v),
            Which::Compressor => MicSetting::Compressor(v),
        }
    }

    fn text(self, v: i32) -> String {
        match self {
            Which::Gain => gain_text(v),
            Which::Suppression => suppression_text(v),
            Which::Gate => gate_text(v),
            Which::Compressor => compressor_text(v),
        }
    }

    fn label(self) -> String {
        t(match self {
            Which::Gain => "ui.mic_gain",
            Which::Suppression => "ui.mic_noise_suppression",
            Which::Gate => "ui.mic_gate",
            Which::Compressor => "ui.mic_compressor",
        })
    }

    /// A line under the label: what the setting does
    fn hint(self) -> Option<String> {
        match self {
            Which::Gate => Some(t("ui.mic_gate_hint")),
            Which::Compressor => Some(t("ui.mic_compressor_hint")),
            Which::Gain | Which::Suppression => None,
        }
    }
}

/// The switch and the four sliders (`MicProcessingControls`)
pub struct MicProcessingControls {
    source: MicProcessingSource,
    on_change: MicProcessingSave,
    sliders: Vec<MicSlider>,
    /// A call codec's own processing: its Bypass, and whether it is on
    bypass: Option<MicProcessingBypass>,
    bypassed: bool,
    _subscriptions: Vec<Subscription>,
}

impl MicProcessingControls {
    pub fn new(
        source: MicProcessingSource,
        on_change: MicProcessingSave,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> MicProcessingControls {
        let core = app::core(cx);
        let mut subs = vec![cx.observe(&core, |_, _, cx| cx.notify())];
        let current = source(cx).map(|(p, _)| p).unwrap_or_default();
        let mut sliders = Vec::new();
        for (i, which) in Which::ALL.into_iter().enumerate() {
            let (lo, hi) = which.range();
            let state = cx.new(|_| {
                SliderState::new().min(lo as f32).max(hi as f32).step(1.0).default_value(which.value(&current) as f32)
            });
            subs.push(cx.subscribe(&state, move |this: &mut Self, _, ev: &SliderEvent, cx| match ev {
                SliderEvent::Change(v) => {
                    this.sliders[i].held = Some(v.end().round() as i32);
                    cx.notify();
                }
                SliderEvent::Release(_) => this.let_go(i, which, cx),
            }));
            sliders.push(MicSlider { state, held: None, pending: None });
        }
        MicProcessingControls { source, on_change, sliders, bypass: None, bypassed: false, _subscriptions: subs }
    }

    /// A Bypass in place of the on/off switch; a Bypass left on ends with
    /// the dialog
    pub fn set_bypass(&mut self, bypass: MicProcessingBypass, cx: &mut Context<Self>) {
        self.bypass = Some(bypass);
        self._subscriptions.push(cx.on_release(|this: &mut Self, cx: &mut App| {
            if this.bypassed
                && let Some(b) = &this.bypass
            {
                b(false, cx);
            }
        }));
    }

    fn save(&self, s: MicSetting, cx: &mut App) -> Option<Task<bool>> {
        let (p, _) = (self.source)(cx)?;
        Some((self.on_change)(with_setting(&p, s), cx))
    }

    fn let_go(&mut self, i: usize, which: Which, cx: &mut Context<Self>) {
        let held = self.sliders[i].held.take();
        let value = (self.source)(cx).map(|(p, _)| which.value(&p));
        let Some(v) = held.filter(|v| Some(*v) != value) else {
            cx.notify();
            return;
        };
        self.sliders[i].pending = Some(v);
        cx.notify();
        let Some(task) = self.save(which.setting(v), cx) else { return };
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            task.await;
            let _ = this.update(cx, |this, cx| {
                this.sliders[i].pending = None;
                cx.notify();
            });
        })
        .detach();
    }

    fn slider(
        &self,
        i: usize,
        which: Which,
        p: &MicProcessing,
        disabled: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let s = &self.sliders[i];
        let shown = slider_shown(s.held, s.pending, which.value(p));
        // Keep the slider on what it shows (the profile's value once saved)
        if s.held.is_none() && s.state.read(cx).value().end().round() as i32 != shown {
            s.state.update(cx, |st, cx| st.set_value(shown as f32, window, cx));
        }
        let pal = *cx.palette();
        let dim = |on: gpui_kit::Hsla| if disabled { pal.disabled_text } else { on };
        let label = which.label();
        // The label over the slider and its value: the dialog may be narrow
        // (opened from Home), and a slider of a fixed width beside the
        // label left the label no room
        ui::setting_row(cx).child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(theme::S1)
                .child(
                    div()
                        .flex()
                        .items_baseline()
                        .justify_between()
                        .gap(theme::S3)
                        .child(div().min_w_0().text_color(dim(pal.text)).child(label.clone()))
                        .child(div().flex_none().text_color(dim(pal.text_2)).child(which.text(shown))),
                )
                .when_some(which.hint(), |d, h| {
                    d.child(div().text_size(theme::FS_SMALL).text_color(dim(pal.text_2)).child(h))
                })
                .child(Slider::new(&s.state).disabled(disabled).accessibility_label(label)),
        )
    }
}

impl Render for MicProcessingControls {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some((p, disabled)) = (self.source)(cx) else { return div() };
        let slider_off = sliders_disabled(&p, disabled);
        let this = cx.entity().downgrade();
        if self.bypass.is_some() {
            let mut out = div().flex().flex_col().gap(theme::S3).child(ui::toggle(
                "mic-processing-bypass",
                t("ui.bypass"),
                Some(t("ui.bypass_hint").into()),
                self.bypassed,
                false,
                move |v, _, cx| {
                    let v = *v;
                    let _ = this.update(cx, |this, cx| {
                        this.bypassed = v;
                        if let Some(b) = this.bypass.clone() {
                            b(v, cx);
                        }
                        cx.notify();
                    });
                },
                cx,
            ));
            for (i, which) in Which::ALL.into_iter().enumerate() {
                let el = self.slider(i, which, &p, disabled, window, cx);
                out = out.child(el);
            }
            return out;
        }
        let mut out = div().flex().flex_col().gap(theme::S3).child(ui::toggle(
            "mic-processing-enable",
            t("ui.mic_processing_enable"),
            None,
            p.enabled,
            disabled,
            move |v, _, cx| {
                let v = *v;
                let _ = this.update(cx, |this, cx| {
                    if let Some(task) = this.save(MicSetting::Enabled(v), cx) {
                        task.detach();
                    }
                });
            },
            cx,
        ));
        for (i, which) in Which::ALL.into_iter().enumerate() {
            let el = self.slider(i, which, &p, slider_off, window, cx);
            out = out.child(el);
        }
        out
    }
}

#[cfg(test)]
mod slider_tests;

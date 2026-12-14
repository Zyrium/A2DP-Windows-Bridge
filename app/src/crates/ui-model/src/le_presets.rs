//! LE Audio's LC3 presets as the LC3 manual card offers them (BAP 1.0
//! Table 5.2, GMAP 1.0 Table 3.16; le-audio's PresetTable has the rest),
//! and Game Mode (vendor codec, experimental) for headphones that listed it

use ipc::{Device, Profile};

/// A preset's name, sampling rate (Hz), frame (us) and octets per frame
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LePreset {
    pub name: &'static str,
    pub hz: u32,
    pub frame_us: u32,
    pub octets: u32,
}

const fn p(name: &'static str, hz: u32, frame_us: u32, octets: u32) -> LePreset {
    LePreset { name, hz, frame_us, octets }
}

/// The Game Mode preset (le-audio's game_48: 205 octets per 5 ms
/// carry both channels; earbuds of one channel each get game_48_tws, 108
/// octets per 6.25 ms each, under the same name). Experimental: offered only to headphones that
/// listed it at their last stream, never planned on its own.
pub const GAME: &str = "game_48";

/// Every unicast preset, in le-audio's table order, then Game Mode
pub const PRESETS: [LePreset; 29] = [
    p("16_1_1", 16000, 7500, 30),
    p("16_2_1", 16000, 10000, 40),
    p("24_1_1", 24000, 7500, 45),
    p("24_2_1", 24000, 10000, 60),
    p("32_1_1", 32000, 7500, 60),
    p("32_2_1", 32000, 10000, 80),
    p("48_1_1", 48000, 7500, 75),
    p("48_2_1", 48000, 10000, 100),
    p("48_3_1", 48000, 7500, 90),
    p("48_4_1", 48000, 10000, 120),
    p("48_5_1", 48000, 7500, 117),
    p("48_6_1", 48000, 10000, 155),
    p("16_2_2", 16000, 10000, 40),
    p("24_2_2", 24000, 10000, 60),
    p("32_2_2", 32000, 10000, 80),
    p("48_2_2", 48000, 10000, 100),
    p("48_4_2", 48000, 10000, 120),
    p("48_6_2", 48000, 10000, 155),
    p("32_1_gr", 32000, 7500, 60),
    p("32_2_gr", 32000, 10000, 80),
    p("48_1_gr", 48000, 7500, 75),
    p("48_2_gr", 48000, 10000, 100),
    p("48_3_gr", 48000, 7500, 90),
    p("48_4_gr", 48000, 10000, 120),
    p("32_1_gs", 32000, 7500, 60),
    p("32_2_gs", 32000, 10000, 80),
    p("48_1_gs", 48000, 7500, 75),
    p("48_2_gs", 48000, 10000, 100),
    p(GAME, 48000, 5000, 205),
];

pub fn find(name: &str) -> Option<LePreset> {
    PRESETS.iter().copied().find(|p| p.name == name)
}

impl LePreset {
    /// kbit/s of one channel
    pub fn kbps(&self) -> u32 {
        self.octets * 8 * 1000 / self.frame_us
    }

    /// "48 kHz, 10 ms, 96 kbps": rate, frame and the bit rate of one
    /// channel (each earbud's, or each side's)
    pub fn label(&self) -> String {
        // Game Mode has two forms (5 ms for both sides in one frame, 6.25 ms
        // per earbud) and the headphones decide which: the rate only
        if self.name == GAME {
            return format!("{} kHz", self.hz / 1000);
        }
        let ms = if self.frame_us == 7500 { "7.5".to_owned() } else { (self.frame_us / 1000).to_string() };
        format!("{} kHz \u{b7} {ms} ms \u{b7} {} kbps", self.hz / 1000, self.kbps())
    }

    /// What the preset is for (a translation key): BAP's high reliability
    /// ("_2", music), BAP's low latency ("_1"), GMAP's game presets
    pub fn kind_key(&self) -> &'static str {
        if self.name == GAME {
            "ui.codecs.le_kind_vendor_game"
        } else if self.name.ends_with("_2") {
            "ui.codecs.le_kind_music"
        } else if self.name.ends_with("_gr") || self.name.ends_with("_gs") {
            "ui.codecs.le_kind_game"
        } else {
            "ui.codecs.le_kind_low_latency"
        }
    }

    /// A note shown after the preset's name (a translation key): Game
    /// Mode's "vendor codec, experimental"
    pub fn note_key(&self) -> Option<&'static str> {
        (self.name == GAME).then_some("ui.codecs.le_vendor_experimental")
    }
}

fn sink(name: &str) -> bool {
    !name.ends_with("_gs")
}

/// Offered only when the headphones listed it
fn experimental(name: &str) -> bool {
    name == GAME
}

fn mic(name: &str) -> bool {
    name.ends_with("_1") || name.ends_with("_gs")
}

/// Every preset for the music and for the microphone
pub fn all() -> (Vec<&'static str>, Vec<&'static str>) {
    let pick = |keep: fn(&str) -> bool| {
        PRESETS.iter().filter(|p| keep(p.name) && !experimental(p.name)).map(|p| p.name).collect()
    };
    (pick(sink), pick(mic))
}

/// The presets offered for the music and for the microphone: those the
/// device allowed at its last stream, else all of them (not known yet)
pub fn choices(device: &Device) -> (Vec<&'static str>, Vec<&'static str>, bool) {
    let known = !device.le_presets.is_empty();
    let pick = |list: &[String], keep: fn(&str) -> bool| -> Vec<&'static str> {
        PRESETS
            .iter()
            .filter(|p| keep(p.name) && if known { list.iter().any(|n| n == p.name) } else { !experimental(p.name) })
            .map(|p| p.name)
            .collect()
    };
    (pick(&device.le_presets, sink), pick(&device.le_mic_presets, mic), known)
}

/// The call codec cards with their own microphone adjustments and EQ
/// (Profile.call_mic_processing, call_media_eq): the classic voice codecs,
/// then LE Audio's cards
pub const CALL_CARDS: [&str; 6] = ["cvsd", "msbc", "lc3_swb", "lc3", "lc3_ll", "game"];

/// The call codec card a voice link uses (as the core's
/// Profile::call_card): the classic link's codec, LE Audio's card
pub fn call_card(p: &Profile, voice: &ipc::VoiceStatus) -> String {
    if voice.link == "le" { card_of(p).to_owned() } else { voice.codec.clone() }
}

/// The LE card a profile has chosen: "game" with Game Mode, "lc3_ll" with
/// GMAP low latency, else "lc3". A fixed preset is a developer override,
/// not a card of its own.
pub fn card_of(p: &Profile) -> &'static str {
    if p.le_game {
        "game"
    } else if p.le_low_latency {
        "lc3_ll"
    } else {
        "lc3"
    }
}

/// `p` with the LE card `id` chosen
pub fn choose_card(p: &mut Profile, id: &str) {
    p.le_low_latency = id == "lc3_ll";
    p.le_game = id == "game";
    p.mic_rate = 0;
    // Game Mode chosen by its preset (the LC3 cards' Developer tab, before
    // its card): an LC3 card is LC3 again
    if !p.le_game && p.le_preset == GAME {
        p.le_preset.clear();
    }
}

/// The LE card `id` is offered: Game Mode's (the vendor game codec,
/// experimental) only while Developer > Game Mode is on, or when it is the
/// one `chosen`
pub fn card_offered(settings: &ipc::Settings, id: &str, chosen: &str) -> bool {
    id != "game" || id == chosen || (settings.developer_mode && settings.dev_debug.le_game_mode)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sbc::mock::{sample_device, sample_profile};

    #[test]
    fn labels_a_preset_with_its_rate_frame_and_bit_rate() {
        assert_eq!(find("48_4_1").unwrap().label(), "48 kHz \u{b7} 10 ms \u{b7} 96 kbps");
        assert_eq!(find("48_3_gr").unwrap().label(), "48 kHz \u{b7} 7.5 ms \u{b7} 96 kbps");
        assert_eq!(find("48_6_2").unwrap().kind_key(), "ui.codecs.le_kind_music");
        assert_eq!(find("48_3_gr").unwrap().kind_key(), "ui.codecs.le_kind_game");
        assert_eq!(find("16_2_1").unwrap().kind_key(), "ui.codecs.le_kind_low_latency");
        assert_eq!(find(GAME).unwrap().label(), "48 kHz");
        assert_eq!(find(GAME).unwrap().kind_key(), "ui.codecs.le_kind_vendor_game");
        assert_eq!(find(GAME).unwrap().note_key(), Some("ui.codecs.le_vendor_experimental"));
        assert_eq!(find("48_3_gr").unwrap().note_key(), None);
    }

    #[test]
    fn offers_what_the_device_allowed_else_everything() {
        let mut d = sample_device("AC:80:0A:12:34:56");
        let (sinks, mics, known) = choices(&d);
        assert!(!known);
        assert_eq!(sinks.len(), 24);
        assert!(mics.contains(&"32_2_1") && mics.contains(&"32_1_gs") && !mics.contains(&"48_2_2"));
        d.le_presets = vec!["48_2_2".into(), "48_4_1".into(), "nope".into()];
        d.le_mic_presets = vec!["16_2_1".into()];
        let (sinks, mics, known) = choices(&d);
        assert!(known);
        assert_eq!(sinks, ["48_4_1", "48_2_2"]);
        assert_eq!(mics, ["16_2_1"]);
        // Game Mode (experimental): only when the headphones listed it
        assert!(!all().0.contains(&GAME));
        d.le_presets.push(GAME.into());
        assert!(choices(&d).0.contains(&GAME));
    }

    #[test]
    fn a_card_chosen_sets_low_latency_only() {
        let mut p = Profile { mic_rate: 16000, ..sample_profile() };
        choose_card(&mut p, "lc3_ll");
        assert_eq!((p.le_low_latency, p.mic_rate, card_of(&p)), (true, 0, "lc3_ll"));
        choose_card(&mut p, "lc3");
        assert_eq!((p.le_low_latency, card_of(&p)), (false, "lc3"));
        p.le_preset = GAME.into();
        choose_card(&mut p, "game");
        assert_eq!((p.le_low_latency, p.le_game, card_of(&p)), (false, true, "game"));
        assert_eq!(p.le_preset, GAME);
        choose_card(&mut p, "lc3_ll");
        assert_eq!((p.le_game, card_of(&p), p.le_preset.as_str()), (false, "lc3_ll", ""));
    }
}

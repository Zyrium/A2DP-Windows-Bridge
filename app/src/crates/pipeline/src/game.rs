//! Game Mode (vendor codec, experimental): the le-game-codec crate's
//! encoders in a build with the `le-game-codec` feature (joint-stereo
//! frames, or one-channel frames for earbuds of one channel each); without
//! it there is no encoder (a developer replay still sends captured frames).

#[cfg(feature = "le-game-codec")]
mod imp {
    /// The encoder of one channel slot
    #[derive(Clone)]
    #[expect(clippy::large_enum_variant, reason = "one per channel slot, made when a stream starts")]
    pub enum Encoder {
        /// A joint-stereo frame of the slot's sides
        Joint(le_game_codec::Encoder),
        /// A one-channel frame (an earbud's slot: its sides are the same)
        Mono(le_game_codec::mono::Encoder),
    }

    impl Encoder {
        pub fn encode(&mut self, left: &[f32], right: &[f32], out: &mut [u8]) {
            match self {
                Encoder::Joint(e) => e.encode(left, right, out),
                Encoder::Mono(e) => e.encode(left, out),
            }
        }
    }

    /// A new encoder for one channel slot: `joint`, the joint-stereo form
    pub fn encoder(joint: bool) -> Option<Encoder> {
        Some(if joint {
            Encoder::Joint(le_game_codec::Encoder::new())
        } else {
            Encoder::Mono(le_game_codec::mono::Encoder::new())
        })
    }

    /// Developer A/B switches of the encoders (le_game_codec::tuning),
    /// taken at the next block
    pub fn set_tuning(floor_quantiser: bool, fitted_filters: bool) {
        le_game_codec::tuning::set(floor_quantiser, fitted_filters);
    }

    /// The encoder's silent frame of `octets` bytes
    pub fn silence(joint: bool, octets: usize) -> Option<Vec<u8>> {
        Some(if joint {
            le_game_codec::silence_frame(octets / le_game_codec::BLOCK_BYTES)
        } else {
            le_game_codec::mono::silence_frame()
        })
    }
}

#[cfg(not(feature = "le-game-codec"))]
mod imp {
    /// No encoder in this build
    #[derive(Clone)]
    pub enum Encoder {}

    impl Encoder {
        pub fn encode(&mut self, _left: &[f32], _right: &[f32], _out: &mut [u8]) {
            match *self {}
        }
    }

    pub fn encoder(_joint: bool) -> Option<Encoder> {
        None
    }

    pub fn silence(_joint: bool, _octets: usize) -> Option<Vec<u8>> {
        None
    }

    pub fn set_tuning(_floor_quantiser: bool, _fitted_filters: bool) {}
}

pub use imp::{Encoder, encoder, set_tuning, silence};

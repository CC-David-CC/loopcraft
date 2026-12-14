//! The effects with a module of their own ([`crate::timefx`], [`crate::vocoder`], [`crate::lofi`],
//! [`crate::meter`]): what an effect chain keeps of each, what a block tells them, and the one
//! place that hands a block to the right one. Like every effect's memory, theirs is made with the
//! chain ([`More::new`], off the audio thread) and nothing is allocated as they run.

use loopcraft_project::{PPQ, Plugin, PluginKind};

use crate::lofi::LoFi;
use crate::meter::{Loudness, Maximizer, Peak, Tuner};
use crate::timefx::{Shaper, Stutter};
use crate::vocoder::{Vocoder, Vowel};

/// Where the song is as a block starts, for the effects that follow it rather than a clock of
/// their own: a bounce and the live output then agree, and so do two passes over the same bar.
/// shortcut: a block is taken to run straight on from its first frame, so the one block in which
/// the playhead wraps or a count-in ends is off until its end; hand the effects the block's
/// stretches (as `Renderer::advance` walks them) if that is ever heard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Song {
    /// The playhead at the block's first frame, in ticks from where the time signature in force
    /// there begins (the start of the song, until a signature marker changes it).
    pub pos: f64,
    /// Ticks a frame; 0 while the song stands still.
    pub tps: f64,
    /// Ticks a bar of that signature.
    pub bar: f64,
    /// Whether the mixer plays with its transport stopped (or counting in), rather than the song
    /// playing or a selection being rendered offline: what makes a sound of its own only while
    /// the song runs (the Lo-Fi's hiss and crackle) is silent then.
    pub stopped: bool,
}

impl Default for Song {
    fn default() -> Self {
        Song { pos: 0.0, tps: 0.0, bar: f64::from(PPQ * 4), stopped: false }
    }
}

/// What a block brings an effect besides its sound.
pub(crate) struct Ctx<'a> {
    /// The insert's sidechain bus.
    pub key: &'a [Vec<f32>; 2],
    pub sr: f32,
    pub tempo: f32,
    pub song: Song,
    /// The slot's own dry/wet.
    pub mix: f32,
}

/// Maps every frame of a block (its index, left, right) to its processed frame, at a dry/wet of
/// `mix`. The one loop every effect runs in, and `f` is compiled into it: no call a frame. Each
/// effect's loop is a function of its own: measured, that is faster than all of them inside the
/// one function that picks the effect.
#[inline(never)]
pub(crate) fn run(l: &mut [f32], r: &mut [f32], mix: f32, mut f: impl FnMut(usize, f32, f32) -> (f32, f32)) {
    for (i, (l, r)) in l.iter_mut().zip(r.iter_mut()).enumerate() {
        let (a, b) = f(i, *l, *r);
        *l += (a - *l) * mix;
        *r += (b - *r) * mix;
    }
}

impl Ctx<'_> {
    /// [`run`] at the slot's mix.
    #[inline]
    pub fn run(&self, l: &mut [f32], r: &mut [f32], f: impl FnMut(usize, f32, f32) -> (f32, f32)) {
        run(l, r, self.mix, f);
    }

    /// Seconds a bar takes at the block's tempo.
    pub fn bar_secs(&self) -> f32 {
        (self.song.bar / f64::from(PPQ)) as f32 * 60.0 / self.tempo.clamp(10.0, 999.0)
    }
}

pub(crate) enum More {
    Shaper(Shaper),
    Stutter(Box<Stutter>),
    Vocoder(Box<Vocoder>),
    Vowel(Box<Vowel>),
    LoFi(Box<LoFi>),
    Maximizer(Box<Maximizer>),
    Loudness(Box<Loudness>),
    Tuner(Box<Tuner>),
    Peak(Peak),
}

impl More {
    /// The memory of an effect of `kind` at `sr`; `None` for a kind that is not one of these.
    pub fn new(kind: PluginKind, sr: f32) -> Option<More> {
        Some(match kind {
            PluginKind::VolumeShaper => More::Shaper(Shaper::default()),
            PluginKind::Stutter => More::Stutter(Box::new(Stutter::new(sr))),
            PluginKind::Vocoder => More::Vocoder(Box::default()),
            PluginKind::Formant => More::Vowel(Box::default()),
            PluginKind::LoFi => More::LoFi(Box::new(LoFi::new(sr))),
            PluginKind::Maximizer => More::Maximizer(Box::new(Maximizer::new(sr))),
            PluginKind::Loudness => More::Loudness(Box::new(Loudness::new(sr))),
            PluginKind::Tuner => More::Tuner(Box::new(Tuner::new(sr))),
            PluginKind::PeakController => More::Peak(Peak::default()),
            _ => return None,
        })
    }

    pub fn process(&mut self, p: &Plugin, l: &mut [f32], r: &mut [f32], ctx: &Ctx) {
        match self {
            More::Shaper(fx) => fx.process(p, l, r, ctx),
            More::Stutter(fx) => fx.process(p, l, r, ctx),
            More::Vocoder(fx) => fx.process(p, l, r, ctx),
            More::Vowel(fx) => fx.process(p, l, r, ctx),
            More::LoFi(fx) => fx.process(p, l, r, ctx),
            More::Maximizer(fx) => fx.process(p, l, r, ctx),
            More::Loudness(fx) => fx.process(l, r, ctx),
            More::Tuner(fx) => fx.process(p, l, r),
            More::Peak(fx) => fx.process(p, l, r, ctx),
        }
    }

    /// Lets what has died away in the effect's memory be nothing ([`loopcraft_dsp::settle`]).
    /// Answers whether that memory is empty now.
    pub fn settle(&mut self, floor: f32) -> bool {
        match self {
            More::Vocoder(fx) => fx.settle(floor),
            More::Vowel(fx) => fx.settle(floor),
            More::LoFi(fx) => fx.settle(floor),
            More::Maximizer(fx) => fx.settle(floor),
            More::Loudness(fx) => fx.settle(floor),
            More::Peak(fx) => fx.settle(floor),
            More::Shaper(_) | More::Stutter(_) | More::Tuner(_) => true,
        }
    }

    /// About how many samples [`More::settle`] looks through.
    pub fn size(&self) -> usize {
        match self {
            More::Vocoder(_) => 512,
            _ => 64,
        }
    }

    /// What a meter has measured up to the last block (see `loopcraft_project::loudness` and
    /// `tuner` for what the numbers are); `None` for an effect that measures nothing.
    pub fn readings(&self) -> Option<&[f32]> {
        match self {
            More::Loudness(fx) => Some(fx.readings()),
            More::Tuner(fx) => Some(fx.readings()),
            _ => None,
        }
    }

    /// The level a Peak Controller has followed its input to; `None` for any other effect.
    pub fn level(&self) -> Option<f32> {
        match self {
            More::Peak(fx) => Some(fx.level()),
            _ => None,
        }
    }
}

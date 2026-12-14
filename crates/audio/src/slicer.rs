//! The Slicer's cuts: which frames of its sample a key plays.

use std::sync::Arc;

use loopcraft_dsp::{AudioBuffer, Slicing};
use loopcraft_project::{Plugin, slicer};

use crate::SampleBank;

/// The sample a Slicer plays and how its parameters cut it: slice `n` (see [`Slicing::bounds`])
/// plays on key `ROOT_KEY + n`. `None` while the sample is not in the bank.
pub fn slices<'a>(p: &Plugin, bank: &'a SampleBank) -> Option<(&'a Arc<AudioBuffer>, Slicing<'a>)> {
    let buf = bank.get(&p.sample)?;
    let mode = p.get(slicer::MODE);
    // A sample without a marker inside it is cut at its transients instead.
    let marked = bank.markers.get(&p.sample).filter(|at| at.iter().any(|frame| *frame > 0 && *frame < buf.frames()));
    let slicing = match marked {
        _ if mode < 0.5 => Slicing::Equal(p.get(slicer::SLICES).round() as usize),
        Some(at) if mode >= 1.5 => Slicing::Markers(&at[..]),
        // The more sensitive, the weaker the transients that still start a slice.
        _ => Slicing::Onsets(bank.onsets.get(&p.sample).map_or(&[], |found| &found[..]), (1.0 - p.get(slicer::SENSITIVITY)).powi(2)),
    };
    Some((buf, slicing))
}

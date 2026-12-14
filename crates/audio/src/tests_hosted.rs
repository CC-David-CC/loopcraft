//! Installed plugins in the render, played through a loader of stand-ins: an instrument that
//! holds each note's velocity as a level from the frame it starts to the frame it ends, and an
//! effect that halves what it is handed.

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;
use hosted::{Loader, Plugin as Hosted, Touch};
use loopcraft_project::{EffectSlot, Hosted as Entry, Note as Placed, Plugin};

/// The stand-in instrument: the keys it holds, each with its level.
struct Held(Vec<(u8, f32)>);

impl Hosted for Held {
    fn process(&mut self, notes: &[Note], l: &mut [f32], r: &mut [f32]) {
        let mut next = notes.iter().peekable();
        for (i, (l, r)) in l.iter_mut().zip(r.iter_mut()).enumerate() {
            while let Some(n) = next.next_if(|n| n.at as usize <= i) {
                self.0.retain(|(key, _)| *key != n.key);
                if n.vel > 0.0 {
                    self.0.push((n.key, n.vel));
                }
            }
            let level: f32 = self.0.iter().map(|(_, v)| v * 0.5).sum();
            (*l, *r) = (level, level);
        }
    }

    fn save(&mut self) -> Option<Vec<u8>> {
        Some(vec![self.0.len() as u8])
    }
}

struct Half;

impl Hosted for Half {
    fn process(&mut self, notes: &[Note], l: &mut [f32], r: &mut [f32]) {
        assert!(notes.is_empty(), "an effect is handed no notes");
        l.iter_mut().chain(r.iter_mut()).for_each(|x| *x *= 0.5);
    }
}

/// The stand-in effect that is late: it holds the sound back by `LATE` frames, and says so.
struct Late(std::collections::VecDeque<(f32, f32)>);

const LATE: usize = 100;

impl Hosted for Late {
    fn process(&mut self, _notes: &[Note], l: &mut [f32], r: &mut [f32]) {
        for (l, r) in l.iter_mut().zip(r.iter_mut()) {
            self.0.push_back((*l, *r));
            (*l, *r) = self.0.pop_front().unwrap_or_default();
        }
    }

    fn latency(&self) -> usize {
        LATE
    }
}

/// The stand-in that keeps what it is handed, in [`TOUCHED`].
struct Touched;

static TOUCHED: Mutex<Vec<Note>> = Mutex::new(Vec::new());

impl Hosted for Touched {
    fn process(&mut self, notes: &[Note], _l: &mut [f32], _r: &mut [f32]) {
        TOUCHED.lock().unwrap().extend_from_slice(notes);
    }
}

/// The loads of the plugin with uid [`COUNTED`], which only the test that counts them uses: the
/// other tests load theirs at the same time.
static LOADS: AtomicUsize = AtomicUsize::new(0);
const COUNTED: u64 = 77;

struct Stand;

impl Loader for Stand {
    fn load(&self, entry: &Entry, _state: &[u8], _rate: f32, max_block: usize) -> Result<Box<dyn Hosted>, String> {
        assert_eq!(max_block, hosted::MAX_BLOCK);
        if entry.uid == COUNTED {
            LOADS.fetch_add(1, Ordering::SeqCst);
        }
        match entry.id.as_str() {
            "held" => Ok(Box::new(Held(Vec::new()))),
            "half" => Ok(Box::new(Half)),
            "touched" => Ok(Box::new(Touched)),
            "late" => Ok(Box::new(Late(std::iter::repeat_n((0.0, 0.0), LATE).collect()))),
            _ => Err(format!("no plugin {}", entry.id)),
        }
    }
}

fn entry(id: &str, uid: u64) -> Entry {
    Entry { path: "stand.clap".into(), id: id.into(), name: id.into(), uid, ..Entry::default() }
}

/// A project at 120 BPM whose one channel is the stand-in instrument, centred, at full level.
fn project() -> Project {
    hosted::set_loader(Box::new(Stand));
    let mut p = Project { tempo: 120.0, ..Project::default() };
    p.channels[0].plugin = Plugin::of_hosted(entry("held", 1), true);
    p.channels[0].volume = 1.0;
    p
}

#[test]
fn a_hosted_instrument_starts_and_ends_each_note_at_its_frame() {
    let mut p = project();
    let id = p.channels[0].id;
    // A step at 120 BPM is an eighth of a second: the note sounds from 0.25 s to 0.375 s.
    p.patterns[0].notes.insert(id, vec![Placed { start: 2 * STEP, len: STEP, vel: 1.0, ..Placed::default() }]);
    let out = render_offline(Arc::new(p), Arc::new(SampleBank::new()), 8000, PlayMode::Pattern(0), 0.0);
    let left = &out.channels[0];
    let master = 0.5;
    assert_eq!(left[1999], 0.0, "silent before the note");
    assert!((left[2000] - master).abs() < 1e-4, "on from its first frame: {}", left[2000]);
    assert!((left[2999] - master).abs() < 1e-4);
    assert_eq!(left[3000], 0.0, "off from the frame it ends");
}

#[test]
fn touches_played_live_reach_a_hosted_instrument_once_and_before_the_notes_they_shape() {
    let mut p = project();
    p.channels[0].plugin = Plugin::of_hosted(entry("touched", 5), true);
    let mut r = Renderer::new(Arc::new(p), Arc::new(SampleBank::new()), 8000.0);
    let mut out = vec![0.0; 2 * 256];
    r.note_on(0, 60, 1.0);
    r.bend(0, 0.5);
    r.press(0, Some(60), 0.25);
    r.press(0, None, 2.0);
    r.press(1, None, 1.0);
    r.render(&mut out);
    let got = std::mem::take(&mut *TOUCHED.lock().unwrap());
    let touches = |touch| got.iter().filter(|n| n.touch == touch).map(|n| (n.key, n.vel)).collect::<Vec<_>>();
    assert_eq!(touches(Touch::Bend), [(0, 0.5)]);
    assert_eq!(touches(Touch::Pressure), [(60, 0.25)]);
    assert_eq!(touches(Touch::ChannelPressure), [(0, 1.0)], "held to 0–1; another channel's is not handed over");
    assert_eq!(got.last().map(|n| (n.touch, n.key, n.vel)), Some((Touch::Key, 60, 1.0)), "the note starts after its touches");
    r.render(&mut out);
    assert!(TOUCHED.lock().unwrap().is_empty(), "a touch is handed over once");
}

#[test]
fn a_hosted_effect_works_on_its_track_and_one_that_does_not_load_passes_the_sound() {
    let mut p = project();
    let id = p.channels[0].id;
    p.patterns[0].notes.insert(id, vec![Placed { start: 0, len: 4 * STEP, vel: 1.0, ..Placed::default() }]);
    let level = |p: &Project| render_offline(Arc::new(p.clone()), Arc::new(SampleBank::new()), 8000, PlayMode::Pattern(0), 0.0).channels[0][100];
    let dry = level(&p);
    assert!(dry > 0.0);
    p.mixer[0].effects.push(EffectSlot { plugin: Plugin::of_hosted(entry("half", 2), false), ..EffectSlot::default() });
    assert!((level(&p) - dry * 0.5).abs() < 1e-6, "halved");
    p.mixer[0].effects[0].mix = 0.5;
    assert!((level(&p) - dry * 0.75).abs() < 1e-6, "half wet");
    p.mixer[0].effects[0].plugin = Plugin::of_hosted(entry("missing", 2), false);
    assert!((level(&p) - dry).abs() < 1e-6, "one that did not load passes the sound through");
}

#[test]
fn a_held_note_ends_with_its_note_off_and_the_copies_survive_a_new_build() {
    let mut p = project();
    p.channels[0].plugin = Plugin::of_hosted(entry("held", COUNTED), true);
    let p = Arc::new(p);
    let mut r = Renderer::new(p.clone(), Arc::new(SampleBank::new()), 8000.0);
    let mut out = vec![0.0; 2 * 256];
    r.note_on(0, 60, 1.0);
    r.render(&mut out);
    assert!(out[0] > 0.0, "the held note sounds from the block it starts in");
    r.note_off(0, 60);
    r.render(&mut out);
    assert_eq!(out[0], 0.0, "and ends at the start of the block after its note off");

    let before = LOADS.load(Ordering::SeqCst);
    let rebuilt = Hosts::build(&p, 8000.0, &r.hosts());
    assert_eq!(LOADS.load(Ordering::SeqCst), before, "a build keeps the copies it can");
    assert!(Arc::ptr_eq(rebuilt.get(COUNTED).unwrap(), r.hosts().get(COUNTED).unwrap()));
    let _ = Hosts::build(&p, 16000.0, &r.hosts());
    assert_eq!(LOADS.load(Ordering::SeqCst), before + 1, "a new rate loads it again");

    let mut stored = (*p).clone();
    assert_eq!(r.hosts().store(&mut stored), 1);
    assert_eq!(stored.channels[0].plugin.hosted.as_ref().unwrap().state_bytes(), vec![0]);
}

#[test]
fn a_key_let_go_while_its_instrument_was_busy_leaves_no_note_held() {
    use loopcraft_project::envelope_controller as ev;
    // The stand-in instrument and an Envelope Controller that follows its notes.
    let mut p = project();
    let mut envelope = Plugin::new(PluginKind::EnvelopeController);
    for (param, value) in [(ev::ATTACK, 1.0), (ev::DECAY, 1.0), (ev::SUSTAIN, 1.0), (ev::RELEASE, 5.0)] {
        envelope.set(param, value);
    }
    p.mixer[3].effects = vec![EffectSlot { plugin: envelope, ..EffectSlot::default() }];
    let mut r = Renderer::new(Arc::new(p), Arc::new(SampleBank::new()), 8000.0);
    let level = |r: &Renderer| r.fx.get(3).and_then(|chain| chain.level(0)).unwrap_or(f32::NAN);
    let mut out = vec![0.0; 2 * 256];
    let shared = r.hosts().get(1).cloned();
    let Some(shared) = shared else { panic!("the stand-in is loaded") };

    // A key pressed and let go while the instrument's editor holds it: the note is never handed
    // to it, and once it is free again it plays nothing.
    {
        let _busy = shared.lock().unwrap();
        r.note_on(0, 60, 1.0);
        r.render(&mut out);
        r.render(&mut out);
        r.note_off(0, 60);
    }
    for _ in 0..10 {
        r.render(&mut out);
    }
    assert!(out.iter().all(|s| *s == 0.0), "no note is left held");
    assert!(r.pending.is_empty());
    assert!(level(&r) < 0.01, "and the controller let go: {}", level(&r));

    // A key it was handed while free, let go while busy: it is let go of once it is free.
    r.note_on(0, 62, 1.0);
    r.render(&mut out);
    assert!(out[0] > 0.0 && level(&r) > 0.5, "it sounds and the controller follows");
    {
        let _busy = shared.lock().unwrap();
        r.render(&mut out);
        r.note_off(0, 62);
        r.render(&mut out);
    }
    for _ in 0..10 {
        r.render(&mut out);
    }
    assert!(out.iter().all(|s| *s == 0.0) && r.pending.is_empty(), "its note off reached it");
    assert!(level(&r) < 0.01, "{}", level(&r));
}

/// [`project`] with an Envelope Controller on mixer track 3 that follows every note within
/// milliseconds, and its level after the last block.
fn enveloped() -> (Project, fn(&Renderer) -> f32) {
    use loopcraft_project::envelope_controller as ev;
    let mut p = project();
    let mut envelope = Plugin::new(PluginKind::EnvelopeController);
    for (param, value) in [(ev::ATTACK, 1.0), (ev::DECAY, 1.0), (ev::SUSTAIN, 1.0), (ev::RELEASE, 5.0)] {
        envelope.set(param, value);
    }
    p.mixer[3].effects = vec![EffectSlot { plugin: envelope, ..EffectSlot::default() }];
    (p, |r: &Renderer| r.fx.get(3).and_then(|chain| chain.level(0)).unwrap_or(f32::NAN))
}

/// Renders a block of 256 frames of `r`: whether the instrument still sounds at its end.
fn sounds(r: &mut Renderer) -> bool {
    let mut out = vec![0.0; 2 * 256];
    r.render(&mut out);
    out.last().is_some_and(|s| *s != 0.0)
}

#[test]
fn a_hosted_note_and_its_controller_let_go_together_whatever_the_tempo_does() {
    // A beat-long note at 120 BPM (half a second); a quarter of a second in, the tempo halves, so
    // the quarter it has left takes half a second: it ends at 0.75 s, the instrument's and the
    // controller's alike.
    let (mut p, level) = enveloped();
    let id = p.channels[0].id;
    p.patterns[0].notes.insert(id, vec![Placed { start: 0, len: 4 * STEP, vel: 1.0, ..Placed::default() }]);
    let mut r = Renderer::new(Arc::new(p.clone()), Arc::new(SampleBank::new()), 8000.0);
    r.play();
    let secs = |n: usize| (n * 256) as f64 / 8000.0;
    let mut n = 0;
    while secs(n) < 0.25 {
        sounds(&mut r);
        n += 1;
    }
    r.set_project(Arc::new(Project { tempo: 60.0, ..p }));
    let mut heard = Vec::new();
    while secs(n) < 1.0 {
        let on = sounds(&mut r);
        n += 1;
        heard.push((secs(n), on, level(&r)));
    }
    for (t, on, level) in heard {
        assert_eq!(on, level > 0.5, "at {t} s the instrument {} and the controller is at {level}", if on { "sounds" } else { "is silent" });
        assert_eq!(on, t < 0.75, "at {t} s");
    }
}

#[test]
fn a_hosted_note_and_its_controller_let_go_where_a_launched_clip_is_cut() {
    use loopcraft_project::perform::{LaunchMode, Quantize};
    let (mut p, level) = enveloped();
    let id = p.channels[0].id;
    p.patterns[0].notes.insert(id, vec![Placed { start: 0, len: 3 * PPQ, vel: 1.0, ..Placed::default() }]);
    p.clips = vec![loopcraft_project::Clip {
        track: 0,
        start: 0,
        len: 4 * PPQ,
        offset: 0,
        source: loopcraft_project::ClipSource::Pattern { index: 0 },
        muted: false,
        group: 0,
        audio: Default::default(),
    }];
    let mut r = Renderer::new(Arc::new(p), Arc::new(SampleBank::new()), 8000.0);
    r.mode = PlayMode::Song;
    r.perform(true, 0.0);
    assert!(r.launch(0, Some(0), LaunchMode::Gate, Quantize::None).is_some());
    r.play();
    for _ in 0..8 {
        sounds(&mut r);
    }
    assert!(sounds(&mut r) && level(&r) > 0.9, "held: {}", level(&r));
    r.release(0, 0);
    sounds(&mut r);
    assert!(!sounds(&mut r), "the instrument lets go with the clip");
    assert!(level(&r) < 0.05, "and so does the controller: {}", level(&r));
    assert!(r.pending.is_empty());
}

#[test]
fn a_clip_cut_while_its_instrument_is_busy_leaves_no_note_held() {
    use loopcraft_project::perform::{LaunchMode, Quantize};
    let (mut p, level) = enveloped();
    let id = p.channels[0].id;
    p.patterns[0].notes.insert(id, vec![Placed { start: 0, len: 3 * PPQ, vel: 1.0, ..Placed::default() }]);
    p.clips = vec![loopcraft_project::Clip {
        track: 0,
        start: 0,
        len: 4 * PPQ,
        offset: 0,
        source: loopcraft_project::ClipSource::Pattern { index: 0 },
        muted: false,
        group: 0,
        audio: Default::default(),
    }];
    let mut r = Renderer::new(Arc::new(p), Arc::new(SampleBank::new()), 8000.0);
    let Some(shared) = r.hosts().get(1).cloned() else { panic!("the stand-in is loaded") };
    r.mode = PlayMode::Song;
    r.perform(true, 0.0);
    assert!(r.launch(0, Some(0), LaunchMode::Gate, Quantize::None).is_some());
    // The clip's note is due while the instrument's editor holds it, and the clip is cut before
    // it is free again: the note is never handed to it.
    {
        let _busy = shared.lock().unwrap();
        r.play();
        for _ in 0..4 {
            sounds(&mut r);
        }
        r.release(0, 0);
        sounds(&mut r);
        sounds(&mut r);
    }
    let heard: Vec<bool> = (0..10).map(|_| sounds(&mut r)).collect();
    assert!(heard.iter().all(|on| !on), "no note is left held: {heard:?}");
    assert!(r.pending.is_empty());
    assert!(level(&r) < 0.01, "and the controller let go: {}", level(&r));
}

#[test]
fn a_plugin_that_reports_a_delay_is_made_up_for_on_the_paths_beside_it() {
    use loopcraft_project::Channel;
    let mut p = project();
    // Two copies of the instrument, a note each at 0.25 s: one through the late effect on track 1,
    // one straight through track 2.
    p.channels[0].insert = 1;
    p.mixer[1].effects.push(EffectSlot { plugin: Plugin::of_hosted(entry("late", 3), false), ..EffectSlot::default() });
    let other = p.add_channel(Channel { plugin: Plugin::of_hosted(entry("held", 4), true), volume: 1.0, insert: 2, ..Channel::default() }).unwrap();
    for ch in [0, other] {
        let id = p.channels[ch].id;
        p.patterns[0].notes.insert(id, vec![Placed { start: 2 * STEP, len: STEP, vel: 1.0, ..Placed::default() }]);
    }
    let out = render_offline(Arc::new(p), Arc::new(SampleBank::new()), 8000, PlayMode::Pattern(0), 0.0);
    let left = &out.channels[0];
    // Both arrive together, where the note is: the export cuts what the mix is late by.
    assert_eq!(left[1999], 0.0);
    assert!((left[2000] - 1.0).abs() < 1e-4, "both notes from the same frame: {}", left[2000]);
    assert_eq!(super::hosted::delay(3), LATE);
}

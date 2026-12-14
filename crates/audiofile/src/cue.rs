//! Cue points of a RIFF/WAVE file: the `cue ` chunk, from the RIFF/WAVE specification. Each point
//! is 24 bytes: its id, its place in a playlist, the chunk it points into, that chunk's start, the
//! block start and the sample offset in that chunk, which is the frame it marks. Every byte is
//! treated as hostile: sizes and counts are checked against the file, and what does not fit is
//! left out.

/// The bytes of one cue point.
const POINT: usize = 24;

/// The most cue points read from, or written into, one file.
pub const MAX_CUES: usize = 4096;

/// The sizes an RF64 or BW64 file (EBU Tech 3306, ITU-R BS.2088) gives in its `ds64` chunk, which
/// comes first, for chunks too large for the 32 bits of their own size field (which then reads
/// `0xFFFFFFFF`): the data chunk's, and those of its table, by chunk id.
fn wide_sizes(bytes: &[u8]) -> Vec<(&[u8], u64)> {
    if bytes.get(12..16) != Some(b"ds64") {
        return Vec::new();
    }
    let size = u32_at(bytes, 16).map_or(0, |n| n as usize);
    let ds64 = bytes.get(20..).unwrap_or_default();
    let ds64 = ds64.get(..size.min(ds64.len())).unwrap_or_default();
    // riffSize, dataSize and sampleCount (8 bytes each), then the table: its length and entries
    // of an id and an 8-byte size.
    let table = u32_at(ds64, 24).map_or(0, |n| n as usize);
    let entries = ds64.get(28..).unwrap_or_default().chunks_exact(12).take(table).filter_map(|entry| Some((entry.get(..4)?, u64_at(entry, 4)?)));
    u64_at(ds64, 8).map(|data| (&b"data"[..], data)).into_iter().chain(entries).collect()
}

/// The chunks of a RIFF/WAVE file (or of an RF64 or BW64 one) after its header, each as (id,
/// body). A chunk cut short by the end of the file is given as far as it goes; nothing at all for
/// what is not a WAVE file.
fn chunks(bytes: &[u8]) -> impl Iterator<Item = (&[u8], &[u8])> {
    let head = bytes.get(..4);
    let wave = bytes.get(8..12) == Some(b"WAVE") && matches!(head, Some(b"RIFF" | b"RF64" | b"BW64"));
    let wide = if wave && head != Some(b"RIFF") { wide_sizes(bytes) } else { Vec::new() };
    let mut at = if wave { 12 } else { bytes.len() };
    std::iter::from_fn(move || {
        if at >= bytes.len() {
            return None;
        }
        let id = bytes.get(at..at + 4)?;
        let short = u32_at(bytes, at + 4)?;
        let size = match wide.iter().find(|(of, _)| *of == id) {
            Some(&(_, size)) if short == u32::MAX => usize::try_from(size).unwrap_or(usize::MAX),
            _ => usize::try_from(short).unwrap_or(usize::MAX),
        };
        let start = at + 8;
        // The body as far as the file goes (bounded before it is added, so a declared size near
        // the top of a 32-bit address space cannot overflow); a chunk that runs past the end is the last.
        let left = bytes.len().saturating_sub(start);
        let body = bytes.get(start..start + size.min(left))?;
        // A chunk of an odd size is followed by a pad byte.
        at = if size < left { start + size + (size & 1) } else { bytes.len() };
        Some((id, body))
    })
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

fn u64_at(bytes: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_le_bytes(bytes.get(at..at.checked_add(8)?)?.try_into().ok()?))
}

/// The frames the cue points of a WAV file mark, in order and each once. Empty for a file without
/// any, and for one that is not a WAVE file (RIFF, RF64 or BW64); a cue chunk cut short keeps the
/// points it holds whole. A point's frame is its sample offset (0 too); its playlist position is a place in the
/// order a playlist plays the file in, not in the audio, and is not read.
pub fn wav_markers(bytes: &[u8]) -> Vec<usize> {
    let mut frames: Vec<usize> = chunks(bytes)
        .filter(|(id, _)| *id == b"cue ")
        .flat_map(|(_, body)| {
            let count = u32_at(body, 0).map_or(0, |n| n as usize);
            body.get(4..).unwrap_or_default().chunks_exact(POINT).take(count)
        })
        .filter_map(|point| usize::try_from(u32_at(point, 20)?).ok())
        .take(MAX_CUES)
        .collect();
    frames.sort_unstable();
    frames.dedup();
    frames
}

/// `wav` (a RIFF/WAVE file) with a cue point at each of `frames` (the first [`MAX_CUES`] that fit
/// a WAV file's 32 bits), in a `cue ` chunk after the others. As it was for no frames, and for
/// what is not a RIFF/WAVE file.
pub fn mark_wav(mut wav: Vec<u8>, frames: &[usize]) -> Vec<u8> {
    let frames: Vec<u32> = frames.iter().filter_map(|f| u32::try_from(*f).ok()).take(MAX_CUES).collect();
    if frames.is_empty() || wav.get(..4) != Some(b"RIFF") || wav.get(8..12) != Some(b"WAVE") {
        return wav;
    }
    if wav.len() % 2 == 1 {
        wav.push(0);
    }
    let size = (4 + POINT * frames.len()) as u32;
    wav.extend_from_slice(b"cue ");
    wav.extend_from_slice(&size.to_le_bytes());
    wav.extend_from_slice(&(frames.len() as u32).to_le_bytes());
    for (id, frame) in (1u32..).zip(frames) {
        for field in [id.to_le_bytes(), frame.to_le_bytes(), *b"data", [0; 4], [0; 4], frame.to_le_bytes()] {
            wav.extend_from_slice(&field);
        }
    }
    let riff = u32::try_from(wav.len() - 8).unwrap_or(u32::MAX);
    wav[4..8].copy_from_slice(&riff.to_le_bytes());
    wav
}

#[cfg(test)]
mod tests {
    use loopcraft_dsp::AudioBuffer;

    use super::*;
    use crate::{WavFormat, decode, encode_wav};

    /// A second of a mono tone at 8 kHz, as a 16-bit WAV file.
    fn wav() -> Vec<u8> {
        encode_wav(&AudioBuffer { sample_rate: 8000, channels: vec![(0..8000).map(|i| (i as f32 * 0.05).sin() * 0.5).collect()] }, WavFormat::Pcm16)
    }

    /// The fixture: the tone with three cue points, given out of order.
    fn marked() -> Vec<u8> {
        mark_wav(wav(), &[6000, 2000, 4000])
    }

    #[test]
    fn three_cue_points_are_read_back_in_order_and_the_audio_is_untouched() {
        let file = marked();
        assert_eq!(wav_markers(&file), [2000, 4000, 6000]);
        assert_eq!(u32_at(&file, 4).map(|n| n as usize), Some(file.len() - 8), "the RIFF size covers the new chunk");
        let (plain, cued) = (decode(wav(), Some("wav")).unwrap(), decode(file, Some("wav")).unwrap());
        assert_eq!(plain.channels, cued.channels);
        assert!(wav_markers(&wav()).is_empty(), "a file without a cue chunk has no markers");
    }

    /// A file put together field by field from the specification, not by [`mark_wav`]: 8000 frames
    /// of 16-bit mono silence, then a cue chunk whose points (id, playlist position, chunk, chunk
    /// start, block start, sample offset) have positions that differ from their offsets.
    fn authored(points: &[(u32, u32, u32)]) -> Vec<u8> {
        let le = |n: u32| n.to_le_bytes();
        let fmt = [&1u16.to_le_bytes()[..], &1u16.to_le_bytes(), &le(8000), &le(16000), &2u16.to_le_bytes(), &16u16.to_le_bytes()].concat();
        let cue: Vec<u8> = le(points.len() as u32)
            .into_iter()
            .chain(points.iter().flat_map(|&(id, position, offset)| [le(id), le(position), *b"data", le(0), le(0), le(offset)].concat()))
            .collect();
        let body = [&b"WAVE"[..], b"fmt ", &le(16), &fmt, b"data", &le(16000), &[0; 16000], b"cue ", &le(cue.len() as u32), &cue].concat();
        [&b"RIFF"[..], &le(body.len() as u32), &body].concat()
    }

    #[test]
    fn the_sample_offset_is_the_frame_even_at_zero_and_doubles_count_once() {
        // Ids out of order, playlist positions that are no frames of the audio, a point at frame 0.
        let file = authored(&[(7, 3, 6000), (2, 5000, 0), (9, 1, 2000), (4, 2, 2000)]);
        assert_eq!(decode(file.clone(), Some("wav")).unwrap().frames(), 8000, "the fixture is a WAV file");
        assert_eq!(wav_markers(&file), [0, 2000, 6000]);
        assert_eq!(wav_markers(&mark_wav(wav(), &[100, 100, 100])), [100]);
    }

    /// [`authored`] as an RF64 or BW64 file: a `ds64` chunk first, holding the sizes of the file
    /// and of its data chunk, which says `0xFFFFFFFF` itself. With `junk`, a chunk before the data
    /// whose size is in the ds64 chunk's table too.
    fn wide(head: &[u8; 4], points: &[(u32, u32, u32)], junk: bool) -> Vec<u8> {
        let riff = authored(points);
        let (le, le64) = (|n: u32| n.to_le_bytes(), |n: u64| n.to_le_bytes());
        // fmt (8 + 16) after "WAVE": the data chunk, then the cue chunk.
        let rest = &riff[12..];
        let (fmt, data, cue) = (&rest[..24], &rest[32..32 + 16000], &rest[32 + 16000..]);
        let (table, junk): (Vec<u8>, Vec<u8>) =
            if junk { ([&le(1)[..], b"junk", &le64(6)].concat(), [&b"junk"[..], &le(u32::MAX), &[1; 6]].concat()) } else { (le(0).to_vec(), Vec::new()) };
        let ds64 = [&le64(0)[..], &le64(16000), &le64(8000), &table].concat();
        let body = [&b"WAVE"[..], b"ds64", &le(ds64.len() as u32), &ds64, fmt, &junk, b"data", &le(u32::MAX), data, cue].concat();
        [&head[..], &le(u32::MAX), &body].concat()
    }

    #[test]
    fn rf64_and_bw64_files_are_walked_by_their_ds64_sizes() {
        let points = [(1, 0, 6000), (2, 0, 2000), (3, 0, 4000)];
        for head in [b"RF64", b"BW64"] {
            let file = wide(head, &points, false);
            assert_eq!(decode(file.clone(), Some("wav")).map(|audio| audio.frames()).map_err(|e| e.to_string()), Ok(8000), "the fixture decodes");
            assert_eq!(wav_markers(&file), [2000, 4000, 6000]);
            // A chunk sized by the table is stepped over by that size.
            assert_eq!(wav_markers(&wide(head, &points, true)), [2000, 4000, 6000]);
            // Cut anywhere, it never panics and finds nothing that is not there.
            for cut in 0..file.len() {
                assert!(wav_markers(&file[..cut]).iter().all(|f| [2000, 4000, 6000].contains(f)), "cut at {cut}");
            }
        }
        // Without a ds64 chunk an RF64 file's sizes cannot be known: the walk stops, nothing is read.
        let mut lost = wide(b"RF64", &[(1, 0, 6000)], false);
        lost[12..16].copy_from_slice(b"xxxx");
        assert!(wav_markers(&lost).is_empty());
    }

    #[test]
    fn truncated_and_malformed_cue_chunks_never_panic() {
        let file = marked();
        // Cut anywhere: inside the header, the cue chunk's header, its count, its points.
        for cut in 0..=file.len() {
            let found = wav_markers(&file[..cut]);
            assert!(found.len() <= 3 && found.iter().all(|f| [2000, 4000, 6000].contains(f)), "cut at {cut}: {found:?}");
        }
        // Cut inside the last point: the two whole ones (written first, 6000 and 2000) are kept.
        assert_eq!(wav_markers(&file[..file.len() - 5]), [2000, 6000]);
        // A count far beyond what is there, a size beyond the file, a chunk of the largest size.
        let chunk = file.len() - (12 + 3 * POINT);
        let mut lying = file.clone();
        lying[chunk + 8..chunk + 12].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(wav_markers(&lying), [2000, 4000, 6000]);
        lying[chunk + 4..chunk + 8].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(wav_markers(&lying), [2000, 4000, 6000]);
        let mut huge = wav();
        huge[16..20].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(wav_markers(&huge).is_empty());
        // Not a WAV file at all.
        assert!(wav_markers(b"RIFF\0\0\0\0AVI cue \x04\0\0\0\x01\0\0\0").is_empty());
        assert!(wav_markers(&[0xFF; 100]).is_empty());
    }

    #[test]
    fn nothing_is_written_into_what_is_not_a_wav_file_or_for_no_frames() {
        assert_eq!(mark_wav(wav(), &[]), wav());
        assert_eq!(mark_wav(b"not a wav".to_vec(), &[1, 2]), b"not a wav");
        // (A frame past 32 bits is one only where an index is wider.)
        if let Ok(far) = usize::try_from(1u64 << 32) {
            assert_eq!(wav_markers(&mark_wav(wav(), &[far, 5])), [5], "a frame past 32 bits is left out");
        }
    }
}

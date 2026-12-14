//! What the tool learns from a music file: its length, and the title and artist from its tags
//! (or from its name, "Artist - Title"). Files the game could not decode are turned away here.

use crate::library::Track;
use std::fs::File;
use std::path::Path;
use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::errors::Error;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::{MetadataOptions, MetadataRevision, StandardTagKey};
use symphonia::core::probe::Hint;

/// A track for the music file at `path`, recorded in the library as `recorded`.
pub fn track(path: &Path, recorded: String) -> Result<Track, String> {
    let file = File::open(path).map_err(|error| error.to_string())?;
    let stream = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(extension) = path.extension().and_then(|extension| extension.to_str()) {
        hint.with_extension(extension);
    }
    let mut probed = symphonia::default::get_probe()
        .format(&hint, stream, &FormatOptions::default(), &MetadataOptions::default())
        .map_err(|error| format!("not a music file the game can play ({error})"))?;
    let audio = probed.format.tracks().iter().find(|track| track.codec_params.codec != CODEC_TYPE_NULL).ok_or("no sound in it")?;
    symphonia::default::get_codecs().make(&audio.codec_params, &DecoderOptions::default()).map_err(|error| format!("the game cannot decode it ({error})"))?;
    let (id, params) = (audio.id, audio.codec_params.clone());

    // the tags: in front of the file (ID3), then in the container (Vorbis comments, MP4 atoms)
    let (mut title, mut artist) = (String::new(), String::new());
    let mut read_tags = |revision: &MetadataRevision| {
        for tag in revision.tags() {
            let text = tag.value.to_string().trim().to_string();
            match tag.std_key {
                Some(StandardTagKey::TrackTitle) if title.is_empty() => title = text,
                Some(StandardTagKey::Artist) if artist.is_empty() => artist = text,
                _ => {}
            }
        }
    };
    if let Some(metadata) = probed.metadata.get()
        && let Some(revision) = metadata.current()
    {
        read_tags(revision);
    }
    if let Some(revision) = probed.format.metadata().current() {
        read_tags(revision);
    }

    // the length: from the header, or else by counting the packets
    let frames = match params.n_frames {
        Some(frames) => frames,
        None => {
            let mut frames = 0;
            loop {
                match probed.format.next_packet() {
                    Ok(packet) if packet.track_id() == id => frames += packet.dur,
                    Ok(_) => {}
                    Err(Error::IoError(error)) if error.kind() == std::io::ErrorKind::UnexpectedEof => break,
                    Err(error) => return Err(format!("cannot read it to the end ({error})")),
                }
            }
            frames
        }
    };
    let seconds = match (params.time_base, params.sample_rate) {
        (Some(time_base), _) => {
            let time = time_base.calc_time(frames);
            time.seconds as f64 + time.frac
        }
        (None, Some(rate)) => frames as f64 / rate as f64,
        (None, None) => return Err("its length is unknown".to_string()),
    };
    if seconds <= 0.0 {
        return Err("it has no length".to_string());
    }

    let (named_artist, named_title) = name_parts(path);
    if title.is_empty() {
        title = named_title;
        if artist.is_empty() {
            artist = named_artist;
        }
    }
    Ok(Track { file: recorded, title, artist, seconds })
}

/// The artist and title in a file's name: "Artist - Title.mp3", maybe after a track number
/// ("03 - Artist - Title", "03. Title").
fn name_parts(path: &Path) -> (String, String) {
    let stem = path.file_stem().map_or(String::new(), |stem| stem.to_string_lossy().into_owned());
    let without_number = stem.trim_start_matches(|character: char| character.is_ascii_digit());
    let stem = if without_number.len() < stem.len() && without_number.starts_with([' ', '.', '-', '_']) {
        without_number.trim_start_matches([' ', '.', '-', '_']).to_string()
    } else {
        stem
    };
    match stem.split_once(" - ") {
        Some((artist, title)) => (artist.trim().to_string(), title.trim().to_string()),
        None => (String::new(), stem.trim().to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_give_artist_and_title() {
        let parts = |name: &str| name_parts(Path::new(name));
        assert_eq!(parts("Kavinsky - Nightcall.mp3"), ("Kavinsky".to_string(), "Nightcall".to_string()));
        assert_eq!(parts("03 - Kavinsky - Nightcall.flac"), ("Kavinsky".to_string(), "Nightcall".to_string()));
        assert_eq!(parts("07. Outrun.ogg"), (String::new(), "Outrun".to_string()));
        assert_eq!(parts("1999.mp3"), (String::new(), "1999".to_string()));
    }
}

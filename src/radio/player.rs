//! The sound: a thread of its own holds the audio output and plays what the radio asks for, a
//! music file from a point in it, fading in, under a burst of static when the player tunes to
//! another station. Files are opened and read on that thread and in the audio output's, never
//! in the game's.

use rodio::{Decoder, OutputStream, OutputStreamBuilder, Sink, Source};
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;

/// A song starting from silence fades in over this long, s.
const FADE_IN_SECONDS: f32 = 0.6;
/// The static of tuning in: this long (s), this loud (share of the radio's volume), at this
/// sample rate (Hz). Its hiss is noise smoothed by this share per sample (a low pass), with a
/// crackle in this share of the samples.
const STATIC_SECONDS: f32 = 0.45;
const STATIC_LEVEL: f32 = 0.35;
const STATIC_SAMPLE_RATE: u32 = 44_100;
const STATIC_SMOOTHING: f32 = 0.35;
const CRACKLE_SHARE: f32 = 0.002;

pub enum Request {
    /// Play the file from `offset` (s) on: fading in (`fade`), under static (`tuning`).
    Play { path: PathBuf, offset: f64, fade: bool, tuning: bool },
    /// Silence.
    Stop,
    /// The volume, 0..1.
    Volume(f32),
}

pub struct Player {
    requests: Sender<Request>,
    /// files that could not be played, as messages for the player
    failures: Receiver<String>,
}

impl Player {
    /// Opens the audio output on a thread of its own (None when there is none).
    pub fn start() -> Option<Player> {
        let (requests, inbox) = channel();
        let (failure_sender, failures) = channel();
        let (ready_sender, ready) = channel();
        let spawned = std::thread::Builder::new().name("radio".to_string()).spawn(move || match OutputStreamBuilder::open_default_stream() {
            Ok(mut stream) => {
                stream.log_on_drop(false);
                let _ = ready_sender.send(true);
                serve(&stream, &inbox, &failure_sender);
            }
            Err(error) => {
                eprintln!("Radio: no audio output ({error})");
                let _ = ready_sender.send(false);
            }
        });
        if spawned.is_err() || !ready.recv().unwrap_or(false) {
            return None;
        }
        Some(Player { requests, failures })
    }

    pub fn send(&self, request: Request) {
        // (the thread only ends with the game)
        let _ = self.requests.send(request);
    }

    /// A file that could not be played since the last call, as a message.
    pub fn failure(&self) -> Option<String> {
        self.failures.try_recv().ok()
    }
}

/// The audio thread: plays what is asked for until the game ends.
fn serve(stream: &OutputStream, inbox: &Receiver<Request>, failures: &Sender<String>) {
    // (dropping a sink silences it)
    let mut music: Option<Sink> = None;
    let mut volume = 1.0;
    while let Ok(request) = inbox.recv() {
        match request {
            Request::Play { path, offset, fade, tuning } => {
                music = None;
                if tuning {
                    let hiss = Sink::connect_new(stream.mixer());
                    hiss.set_volume(volume * STATIC_LEVEL);
                    hiss.append(TuningStatic::new());
                    hiss.detach();
                }
                match open(&path, offset) {
                    Ok(source) => {
                        let sink = Sink::connect_new(stream.mixer());
                        sink.set_volume(volume);
                        if fade {
                            sink.append(source.fade_in(Duration::from_secs_f32(FADE_IN_SECONDS)));
                        } else {
                            sink.append(source);
                        }
                        music = Some(sink);
                    }
                    Err(error) => {
                        let _ = failures.send(format!("Radio: cannot play {} ({error})", path.file_name().map_or(path.to_string_lossy(), |name| name.to_string_lossy())));
                    }
                }
            }
            Request::Stop => music = None,
            Request::Volume(value) => {
                volume = value;
                if let Some(sink) = &music {
                    sink.set_volume(value);
                }
            }
        }
    }
}

/// A decoder for the music file, `offset` seconds into it.
fn open(path: &Path, offset: f64) -> Result<Decoder<BufReader<File>>, String> {
    let file = File::open(path).map_err(|error| error.to_string())?;
    let length = file.metadata().map_err(|error| error.to_string())?.len();
    let extension = path.extension().map_or(String::new(), |extension| extension.to_string_lossy().to_lowercase());
    let mut decoder = Decoder::builder()
        .with_data(BufReader::new(file))
        .with_byte_len(length)
        .with_seekable(true)
        // (live radio needs no sample-exact start)
        .with_coarse_seek(true)
        .with_hint(&extension)
        .build()
        .map_err(|error| error.to_string())?;
    if offset > 0.0
        && let Err(error) = decoder.try_seek(Duration::from_secs_f64(offset))
    {
        eprintln!("Radio: {} plays from the start, it cannot be wound on ({error})", path.display());
    }
    Ok(decoder)
}

/// The hiss and crackle of tuning between stations: smoothed noise with clicks in it, fading out.
struct TuningStatic {
    remaining: u32,
    length: u32,
    /// the noise generator's state (xorshift)
    state: u32,
    smoothed: f32,
}

impl TuningStatic {
    fn new() -> TuningStatic {
        let length = (STATIC_SECONDS * STATIC_SAMPLE_RATE as f32) as u32;
        TuningStatic { remaining: length, length, state: 0x9e37_79b9, smoothed: 0.0 }
    }

    /// Noise, -1..1.
    fn noise(&mut self) -> f32 {
        self.state ^= self.state << 13;
        self.state ^= self.state >> 17;
        self.state ^= self.state << 5;
        self.state as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}

impl Iterator for TuningStatic {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.remaining == 0 {
            return None;
        }
        self.remaining -= 1;
        let white = self.noise();
        self.smoothed += (white - self.smoothed) * STATIC_SMOOTHING;
        let crackle = if self.noise().abs() < CRACKLE_SHARE { self.noise().signum() } else { 0.0 };
        let envelope = self.remaining as f32 / self.length as f32;
        Some((self.smoothed + crackle) * envelope)
    }
}

impl Source for TuningStatic {
    fn current_span_len(&self) -> Option<usize> {
        Some(self.remaining as usize)
    }

    fn channels(&self) -> u16 {
        1
    }

    fn sample_rate(&self) -> u32 {
        STATIC_SAMPLE_RATE
    }

    fn total_duration(&self) -> Option<Duration> {
        Some(Duration::from_secs_f32(self.length as f32 / STATIC_SAMPLE_RATE as f32))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A mono 16-bit WAV file of `seconds` at `rate`, each second at a level of its own (second
    /// n at n / 10 of full scale).
    fn stepped_wav(path: &Path, seconds: u32, rate: u32) {
        let samples: Vec<i16> = (0..seconds * rate).map(|sample| ((sample / rate) as f32 / 10.0 * i16::MAX as f32) as i16).collect();
        let data_bytes = samples.len() as u32 * 2;
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(36 + data_bytes).to_le_bytes());
        bytes.extend_from_slice(b"WAVEfmt ");
        // the format chunk: 16 bytes, PCM, mono, the rate, bytes per second, block align, bits
        bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&rate.to_le_bytes());
        bytes.extend_from_slice(&(rate * 2).to_le_bytes());
        bytes.extend_from_slice(&2u16.to_le_bytes());
        bytes.extend_from_slice(&16u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&data_bytes.to_le_bytes());
        for sample in samples {
            bytes.extend_from_slice(&sample.to_le_bytes());
        }
        std::fs::write(path, bytes).unwrap();
    }

    #[test]
    fn files_open_partway_in() {
        let path = std::env::temp_dir().join(format!("gta-pomerania-radio-test-{}.wav", std::process::id()));
        stepped_wav(&path, 5, 8000);
        let mut decoder = open(&path, 2.5).expect("the file opens");
        let first = decoder.next().expect("a sample");
        assert!((first - 0.2).abs() < 0.01, "2.5 s in is the third second: {first}");
        assert!(open(&path.with_extension("missing"), 0.0).is_err());
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn the_static_fades_out() {
        let samples: Vec<f32> = TuningStatic::new().collect();
        assert_eq!(samples.len(), (STATIC_SECONDS * STATIC_SAMPLE_RATE as f32) as usize);
        let loudness = |part: &[f32]| part.iter().map(|sample| sample.abs()).sum::<f32>() / part.len() as f32;
        let tenth = samples.len() / 10;
        assert!(loudness(&samples[..tenth]) > loudness(&samples[samples.len() - tenth..]) * 3.0);
        assert!(samples.iter().all(|sample| sample.abs() <= 2.0));
    }
}

//! The demo build's stand-in for music: a quiet beep each second while the
//! demo song plays, through the app's own audio sink.
//!
//! The demo has no Spotify session, so librespot never plays. The beep
//! takes the path librespot's player would: `RodioSink`, fastframe-audio,
//! cpal and AAudio, so the demo shows that sound reaches the phone's output
//! and keeps playing with the activity in the background. Demo builds only.

use std::f64::consts::TAU;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use librespot_playback::audio_backend::Sink;
use librespot_playback::convert::Converter;
use librespot_playback::decoder::AudioPacket;
use librespot_playback::mixer::NoOpVolume;
use librespot_playback::{NUM_CHANNELS, SAMPLE_RATE};
use spotifast::sink::{AudioControl, DEFAULT_BUFFER_MS, RodioSink};

/// The beep's pitch and level: A4 at about -26 dBFS.
const PITCH: f64 = 440.0;
const LEVEL: f64 = 0.05;

/// Plays the beep while the demo song plays.
#[derive(Default)]
pub struct Tone {
    /// Set to end the thread that plays it.
    stop: Option<Arc<AtomicBool>>,
}

impl Tone {
    pub fn sync(&mut self, playing: bool) {
        match (playing, &self.stop) {
            (true, None) => {
                let stop = Arc::new(AtomicBool::new(false));
                let thread_stop = Arc::clone(&stop);
                match std::thread::Builder::new()
                    .name("sirensong-test-tone".into())
                    .spawn(move || play(&thread_stop))
                {
                    Ok(_) => self.stop = Some(stop),
                    Err(error) => log::warn!("unable to start the test tone: {error}"),
                }
            }
            (false, Some(stop)) => {
                stop.store(true, Ordering::Relaxed);
                self.stop = None;
            }
            _ => {}
        }
    }
}

fn play(stop: &AtomicBool) {
    log::info!("test tone: playing");
    let control = AudioControl::new(DEFAULT_BUFFER_MS);
    let mut sink = RodioSink::new(
        None,
        Arc::new(|message| log::warn!("test tone: {message}")),
        Box::new(NoOpVolume),
        DEFAULT_BUFFER_MS,
        control,
    );
    let mut converter = Converter::new(None);
    let _ = sink.start();
    let channels = usize::from(NUM_CHANNELS);
    // A tenth of a second per packet: one with sound, nine silent.
    let frames = SAMPLE_RATE as usize / 10;
    let mut packet = 0_u64;
    let mut written = 0_u64;
    while !stop.load(Ordering::Relaxed) {
        let beep = packet.is_multiple_of(10);
        let samples = (0..frames)
            .flat_map(|frame| {
                let time = frame as f64 / f64::from(SAMPLE_RATE);
                // Faded in and out over the packet, so it does not click.
                let envelope = (std::f64::consts::PI * frame as f64 / frames as f64).sin();
                let sample = if beep {
                    (TAU * PITCH * time).sin() * LEVEL * envelope
                } else {
                    0.0
                };
                std::iter::repeat_n(sample, channels)
            })
            .collect();
        if let Err(error) = sink.write(AudioPacket::Samples(samples), &mut converter) {
            log::warn!("test tone: {error}");
            break;
        }
        packet += 1;
        written += frames as u64;
        if packet.is_multiple_of(100) {
            log::info!(
                "test tone: {} s written to the output",
                written / u64::from(SAMPLE_RATE)
            );
        }
    }
    let _ = sink.stop();
    log::info!("test tone: stopped");
}

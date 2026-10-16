//! CodeBeats Core Library
//!
//! This library provides the core functionality for CodeBeats, including:
//! - Audio engine and synthesis
//! - Keyboard mapping and configuration
//! - Waveform generation
//! - Real-time audio processing

pub mod audio_engine;
pub mod audio_samples;
pub mod embedded_configs;
pub mod keyboard_config;
pub mod keyboard_mapping;
pub mod sequence_detector;
pub mod waveforms;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use device_query::{DeviceQuery, DeviceState, Keycode};
use keyboard_mapping::{
    KeyboardStateTracker, VirtualKeycode, get_frequency_and_volume_with_config_virtual,
};
use std::fmt;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

type SharedAudioState = Arc<Mutex<audio_engine::AudioState>>;

/// Configuration for the CodeBeats engine
#[derive(Debug, Clone)]
pub struct CodeBeatsConfig {
    pub waveform: waveforms::Waveform,
    pub keyboard_config: keyboard_config::KeyboardConfig,
    pub volume: f32,
    pub verbose: bool,
}

/// What a key press or release did, for display
pub enum NoteEvent {
    Played {
        key: String,
        note: String,
        frequency: f32,
        volume: f32,
    },
    Unmapped {
        key: String,
    },
    Released {
        key: String,
        note: String,
    },
    EasterEgg,
}

impl fmt::Display for NoteEvent {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            NoteEvent::Played {
                key,
                note,
                frequency,
                volume,
            } => write!(
                f,
                "🎵 Key: {key} → {note} ({frequency:.1}Hz, vol: {volume:.2})"
            ),
            NoteEvent::Unmapped { key } => write!(f, "⚪ Key: {key} (unmapped)"),
            NoteEvent::Released { key, note } => write!(f, "🔇 Key: {key} → {note} (released)"),
            NoteEvent::EasterEgg => {
                write!(f, "🎉 Easter egg: おっぽこ　こっぽこ　すってんてん! 💨")
            }
        }
    }
}

/// The main CodeBeats engine
pub struct CodeBeatsEngine {
    audio_state: SharedAudioState,
    device_state: DeviceState,
    keyboard_tracker: KeyboardStateTracker,
    sequence_detector: sequence_detector::SequenceDetector,
    config: CodeBeatsConfig,
    _stream: cpal::Stream,
}

impl CodeBeatsEngine {
    /// Create a new CodeBeats engine with the given configuration
    pub fn new(config: CodeBeatsConfig) -> Result<Self, Box<dyn std::error::Error>> {
        // Check the keyboard first so the macOS permission prompt appears before audio starts
        let device_state = DeviceState::checked_new().ok_or_else(keyboard_access_hint)?;
        let (audio_state, stream) = Self::setup_audio(&config)?;
        let keyboard_tracker = KeyboardStateTracker::new();
        let sequence_detector = sequence_detector::SequenceDetector::new();

        Ok(Self {
            audio_state,
            device_state,
            keyboard_tracker,
            sequence_detector,
            config,
            _stream: stream,
        })
    }

    /// Setup audio system and return audio state with the stream that must stay alive
    fn setup_audio(
        config: &CodeBeatsConfig,
    ) -> Result<(SharedAudioState, cpal::Stream), Box<dyn std::error::Error>> {
        let host = cpal::default_host();
        let device = host.default_output_device().ok_or(
            "No audio output device found.\n  Check that speakers or headphones are connected and enabled in the system sound settings.",
        )?;
        let device_name = device.name().unwrap_or_else(|_| "unknown".to_string());
        let device_config = device.default_output_config().map_err(|e| {
            format!("Cannot read the configuration of audio device '{device_name}': {e}")
        })?;
        let sample_format = device_config.sample_format();

        let sample_rate = device_config.sample_rate().0 as f32;
        let channels = device_config.channels() as usize;
        let audio_state =
            audio_engine::AudioState::new(sample_rate, config.waveform, config.volume);
        let audio_state = Arc::new(Mutex::new(audio_state));
        let audio_state_clone = audio_state.clone();

        let stream = device
            .build_output_stream(
                &device_config.into(),
                move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                    let mut state = audio_state_clone.lock().unwrap();
                    for frame in data.chunks_mut(channels) {
                        let sample = state.generate_sample();
                        frame.fill(sample);
                    }
                },
                |err| {
                    eprintln!("✗ Audio stream error: {err} (was the output device disconnected?)")
                },
                None,
            )
            .map_err(|e| {
                let mut msg = format!("Cannot open audio stream on '{device_name}': {e}");
                if sample_format != cpal::SampleFormat::F32 {
                    msg.push_str(&format!(
                        "\n  The device defaults to {sample_format:?} samples and CodeBeats outputs F32; try another output device, or route audio through PulseAudio/PipeWire on Linux."
                    ));
                }
                msg
            })?;

        stream
            .play()
            .map_err(|e| format!("Cannot start audio playback on '{device_name}': {e}"))?;

        Ok((audio_state, stream))
    }

    /// Poll the keyboard once, play or stop notes for keys that changed
    pub fn process_input(&mut self) -> Vec<NoteEvent> {
        let current_keys: Vec<Keycode> = self.device_state.get_keys();
        let prev_keys = self.keyboard_tracker.get_current_keys();

        let pressed_keys: Vec<Keycode> = current_keys
            .iter()
            .filter(|key| !prev_keys.contains(key))
            .copied()
            .collect();
        let released_keys: Vec<Keycode> = prev_keys
            .iter()
            .filter(|key| !current_keys.contains(key))
            .copied()
            .collect();

        self.keyboard_tracker.update(&pressed_keys, &released_keys);

        let mut events = Vec::new();
        for key in pressed_keys {
            if self.sequence_detector.process_input(key) {
                self.audio_state.lock().unwrap().play_fart_sample(0.7);
                events.push(NoteEvent::EasterEgg);
            }

            if let Some(virtual_key) = self.keyboard_tracker.get_virtual_keycode_for_press(key) {
                events.push(self.handle_key_press(&virtual_key));
            }
        }

        for key in released_keys {
            if let Some(virtual_key) = self.keyboard_tracker.get_virtual_keycode_for_release(key) {
                events.extend(self.handle_key_release(&virtual_key));
            }
        }

        events
    }

    fn handle_key_press(&self, virtual_key: &VirtualKeycode) -> NoteEvent {
        let key = virtual_key.to_string();
        match get_frequency_and_volume_with_config_virtual(
            virtual_key,
            &self.config.keyboard_config,
        ) {
            Some((frequency, volume, note)) => {
                let volume = self
                    .audio_state
                    .lock()
                    .unwrap()
                    .start_note_with_id(&key, frequency, volume);
                NoteEvent::Played {
                    key,
                    note,
                    frequency,
                    volume,
                }
            }
            None => NoteEvent::Unmapped { key },
        }
    }

    fn handle_key_release(&self, virtual_key: &VirtualKeycode) -> Option<NoteEvent> {
        // Always stop by id: the config may have changed while the key was held
        let key = virtual_key.to_string();
        self.audio_state.lock().unwrap().stop_note_with_id(&key);

        get_frequency_and_volume_with_config_virtual(virtual_key, &self.config.keyboard_config)
            .map(|(_, _, note)| NoteEvent::Released { key, note })
    }

    /// Recent output samples for an oscilloscope, oldest first
    pub fn scope(&self) -> Vec<f32> {
        self.audio_state.lock().unwrap().scope()
    }

    pub fn config(&self) -> &CodeBeatsConfig {
        &self.config
    }

    pub fn set_waveform(&mut self, waveform: waveforms::Waveform) {
        self.config.waveform = waveform;
        self.audio_state.lock().unwrap().set_waveform(waveform);
    }

    pub fn set_volume(&mut self, volume: f32) {
        self.config.volume = volume;
        self.audio_state.lock().unwrap().set_master_volume(volume);
    }

    pub fn set_keyboard_config(&mut self, keyboard_config: keyboard_config::KeyboardConfig) {
        self.config.keyboard_config = keyboard_config;
    }

    /// Run the engine in a blocking loop (for CLI usage)
    pub fn run_blocking(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if self.config.verbose {
            println!(
                "🎵 CodeBeats started - {} ({})",
                self.config.keyboard_config.description, self.config.waveform
            );
            println!("💡 Easter egg hint: Try typing 'oppokokoppokosuttenten' for a surprise! 🎉");
        }

        println!("Press Ctrl+C to exit");

        loop {
            for event in self.process_input() {
                if self.config.verbose {
                    println!("{event}");
                }
            }
            thread::sleep(Duration::from_millis(10));
        }
    }
}

/// Explains why the keyboard can't be read on this platform
fn keyboard_access_hint() -> String {
    if cfg!(target_os = "macos") {
        "Cannot read the keyboard: this terminal has no Accessibility permission.\n  Grant it in System Settings → Privacy & Security → Accessibility, then restart the terminal.".to_string()
    } else if cfg!(target_os = "linux") {
        "Cannot read the keyboard: no X11 display found.\n  CodeBeats needs an X11 session with DISPLAY set; Wayland-only, SSH and console sessions are not supported.".to_string()
    } else {
        "Cannot read the keyboard on this system.".to_string()
    }
}

// Re-export commonly used types for external use
pub use audio_engine::AudioState;
pub use keyboard_config::KeyboardConfig;
pub use waveforms::Waveform;

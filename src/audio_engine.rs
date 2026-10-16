//! Audio engine with ADSR envelope system and state management

use crate::audio_samples::{AudioSample, SamplePlayback};
use crate::embedded_configs;
use crate::waveforms::{ADSRParams, Waveform};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Rate limiter to reduce volume for rapid successive key presses
pub struct RateLimiter {
    press_history: HashMap<String, Vec<Instant>>,
    window_duration: Duration,
    volume_reduction_factor: f32,
}

impl RateLimiter {
    pub fn new() -> Self {
        Self {
            press_history: HashMap::new(),
            window_duration: Duration::from_millis(500), // 500ms window
            volume_reduction_factor: 0.7,                // Each rapid press reduces volume by 30%
        }
    }

    /// Record a key press and return volume multiplier based on recent press frequency
    pub fn record_press_and_get_volume_multiplier(&mut self, key_id: &str) -> f32 {
        let now = Instant::now();

        // Get or create press history for this key
        let history = self
            .press_history
            .entry(key_id.to_string())
            .or_insert_with(Vec::new);

        // Remove old presses outside the window
        history.retain(|&press_time| now.duration_since(press_time) <= self.window_duration);

        // Calculate volume multiplier based on recent presses
        let rapid_press_count = history.len() as f32;
        let volume_multiplier = self.volume_reduction_factor.powf(rapid_press_count);

        // Record this press
        history.push(now);

        volume_multiplier
    }
}

#[derive(Clone, Debug)]
pub enum EnvelopeState {
    Attack,
    Decay,
    Sustain,
    Release,
}

/// Individual note state with envelope and synthesis parameters
pub struct NoteState {
    pub frequency: f32,
    pub base_volume: f32,
    pub phase: f32,
    pub envelope_state: EnvelopeState,
    pub envelope_time: f32,
    pub adsr: ADSRParams,
    pub waveform: Waveform,
    pub hold_time: f32,
    pub current_hold_volume: f32,
    pub target_hold_volume: f32,
    /// Envelope value of the last generated sample, for display
    pub level: f32,
}

impl NoteState {
    pub fn new(frequency: f32, volume: f32, adsr_params: ADSRParams, waveform: Waveform) -> Self {
        Self {
            frequency,
            base_volume: volume,
            phase: 0.0,
            envelope_state: EnvelopeState::Attack,
            envelope_time: 0.0,
            adsr: adsr_params,
            waveform,
            hold_time: 0.0,
            current_hold_volume: 1.0,
            target_hold_volume: 1.0,
            level: 0.0,
        }
    }

    /// Update envelope and return current amplitude multiplier
    pub fn update_envelope(&mut self, dt: f32) -> f32 {
        self.envelope_time += dt;

        match self.envelope_state {
            EnvelopeState::Attack => {
                if self.envelope_time >= self.adsr.attack_time {
                    self.envelope_state = EnvelopeState::Decay;
                    self.envelope_time = 0.0;
                    1.0
                } else {
                    // Exponential attack curve for more natural sound
                    let progress = self.envelope_time / self.adsr.attack_time;
                    progress * progress
                }
            }
            EnvelopeState::Decay => {
                if self.envelope_time >= self.adsr.decay_time {
                    self.envelope_state = EnvelopeState::Sustain;
                    self.envelope_time = 0.0;
                    self.adsr.sustain_level
                } else {
                    let progress = self.envelope_time / self.adsr.decay_time;
                    // Exponential decay from 1.0 to sustain_level
                    1.0 - (1.0 - self.adsr.sustain_level) * progress * progress
                }
            }
            EnvelopeState::Sustain => self.adsr.sustain_level,
            EnvelopeState::Release => {
                let progress = self.envelope_time / self.adsr.release_time;
                if progress >= 1.0 {
                    0.0 // Signal for removal
                } else {
                    // Exponential release curve
                    self.adsr.sustain_level * (1.0 - progress * progress)
                }
            }
        }
    }

    /// Generate audio sample for this note
    pub fn generate_sample(&mut self, sample_rate: f32, envelope_multiplier: f32) -> f32 {
        // Generate waveform sample
        let wave_sample = self
            .waveform
            .generate_sample(self.phase, self.frequency, sample_rate);

        // Update smooth hold duration volume
        self.update_smooth_hold_volume(sample_rate);

        // Apply envelope, base volume, and smooth hold duration reduction
        let final_sample =
            wave_sample * self.base_volume * envelope_multiplier * self.current_hold_volume;

        // Update phase
        self.phase += self.frequency / sample_rate;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }

        final_sample
    }

    /// Update smooth hold duration volume to prevent audio crackling
    fn update_smooth_hold_volume(&mut self, sample_rate: f32) {
        self.hold_time += 1.0 / sample_rate;

        // Calculate target volume based on hold duration
        self.target_hold_volume = match self.hold_time {
            t if t < 0.5 => 1.0, // Normal volume for first 0.5 seconds
            t if t < 1.0 => 0.8, // Slight reduction after 0.5s
            t if t < 2.0 => 0.6, // More reduction after 1s
            t if t < 3.0 => 0.4, // Significant reduction after 2s
            t if t < 5.0 => 0.2, // Very quiet after 3s
            _ => 0.1,            // Almost silent after 5s
        };

        // Smoothly interpolate to target volume to prevent crackling
        let volume_change_rate = 0.5; // Volume units per second (slower for smoother transitions)
        let max_change_per_sample = volume_change_rate / sample_rate;

        if self.current_hold_volume < self.target_hold_volume {
            self.current_hold_volume =
                (self.current_hold_volume + max_change_per_sample).min(self.target_hold_volume);
        } else if self.current_hold_volume > self.target_hold_volume {
            self.current_hold_volume =
                (self.current_hold_volume - max_change_per_sample).max(self.target_hold_volume);
        }
    }

    /// Start release phase
    pub fn release(&mut self) {
        if !matches!(self.envelope_state, EnvelopeState::Release) {
            self.envelope_state = EnvelopeState::Release;
            self.envelope_time = 0.0;
        }
    }

    /// Check if note should be removed (fully released)
    pub fn is_finished(&self, envelope_multiplier: f32) -> bool {
        matches!(self.envelope_state, EnvelopeState::Release) && envelope_multiplier <= 0.0
    }
}

/// Number of recent output samples kept for the oscilloscope
pub const SCOPE_LEN: usize = 4096;

/// What is sounding right now, for display
pub struct Visuals {
    /// Recent output samples, oldest first
    pub scope: Vec<f32>,
    /// (frequency, envelope level) of each sounding note
    pub notes: Vec<(f32, f32)>,
}

pub struct AudioState {
    pub active_notes_by_id: HashMap<String, NoteState>,
    sample_rate: f32,
    current_waveform: Waveform,
    master_volume: f32,
    rate_limiter: RateLimiter,
    // Sample playback support
    fart_sample: Option<Arc<AudioSample>>,
    active_sample_playbacks: Vec<SamplePlayback>,
    global_time: f32,
    scope: Vec<f32>,
    scope_pos: usize,
}

impl AudioState {
    pub fn new(sample_rate: f32, waveform: Waveform, master_volume: f32) -> Self {
        // Load the embedded fart sample
        let fart_sample = AudioSample::load_from_bytes(embedded_configs::get_fart_audio_data())
            .map_err(|e| eprintln!("Warning: Could not load embedded fart sample: {}", e))
            .ok()
            .map(Arc::new);

        Self {
            active_notes_by_id: HashMap::new(),
            sample_rate,
            current_waveform: waveform,
            master_volume,
            rate_limiter: RateLimiter::new(),
            fart_sample,
            active_sample_playbacks: Vec::new(),
            global_time: 0.0,
            scope: vec![0.0; SCOPE_LEN],
            scope_pos: 0,
        }
    }

    /// Applies to notes started after the change
    pub fn set_waveform(&mut self, waveform: Waveform) {
        self.current_waveform = waveform;
    }

    /// Applies to notes started after the change
    pub fn set_master_volume(&mut self, volume: f32) {
        self.master_volume = volume;
    }

    pub fn stop_note_with_id(&mut self, id: &str) {
        if let Some(note) = self.active_notes_by_id.get_mut(id) {
            note.release();
        }
    }

    /// Start a note with string-based identifier (for virtual keys)
    pub fn start_note_with_id(&mut self, key_id: &str, frequency: f32, volume: f32) -> f32 {
        // Apply rate limiting - get volume multiplier based on recent press frequency
        let rate_limit_multiplier = self
            .rate_limiter
            .record_press_and_get_volume_multiplier(key_id);
        let adjusted_volume = volume * self.master_volume * rate_limit_multiplier;

        // Handle fart waveform with audio sample
        // Fall back to synthesis if the sample failed to load
        if matches!(self.current_waveform, Waveform::Fart) && self.play_fart_sample(adjusted_volume)
        {
            return adjusted_volume;
        }

        let note_state = NoteState::new(
            frequency,
            adjusted_volume,
            self.current_waveform.adsr(),
            self.current_waveform,
        );
        self.active_notes_by_id
            .insert(key_id.to_string(), note_state);

        adjusted_volume
    }

    /// Generate a single audio sample (main synthesis loop)
    pub fn generate_sample(&mut self) -> f32 {
        let mut sample = 0.0;
        let dt = 1.0 / self.sample_rate;
        let mut to_remove_by_id = Vec::new();

        // Update global time
        self.global_time += dt;

        // Process each active note (string ID-based)
        for (key_id, note_state) in self.active_notes_by_id.iter_mut() {
            // Update envelope
            let envelope_multiplier = note_state.update_envelope(dt);
            note_state.level = envelope_multiplier;

            // Check if note should be removed
            if note_state.is_finished(envelope_multiplier) {
                to_remove_by_id.push(key_id.clone());
                continue;
            }

            // Generate sample for this note
            let note_sample = note_state.generate_sample(self.sample_rate, envelope_multiplier);
            sample += note_sample;
        }

        // Process active sample playbacks (for fart sounds)
        let mut samples_to_remove = Vec::new();
        for (i, playback) in self.active_sample_playbacks.iter_mut().enumerate() {
            if playback.is_finished(self.global_time) {
                samples_to_remove.push(i);
                continue;
            }

            let sample_val = playback.get_current_sample(self.global_time);
            sample += sample_val;
        }

        // Remove finished sample playbacks (in reverse order to maintain indices)
        for &i in samples_to_remove.iter().rev() {
            self.active_sample_playbacks.remove(i);
        }

        // Remove finished notes
        for key_id in to_remove_by_id {
            self.active_notes_by_id.remove(&key_id);
        }

        // Soft-clip the mix so overlapping notes saturate instead of hard clipping
        let sample = sample.tanh();
        self.scope[self.scope_pos] = sample;
        self.scope_pos = (self.scope_pos + 1) % SCOPE_LEN;
        sample
    }

    pub fn visuals(&self) -> Visuals {
        let mut scope = self.scope[self.scope_pos..].to_vec();
        scope.extend_from_slice(&self.scope[..self.scope_pos]);
        let notes = self
            .active_notes_by_id
            .values()
            .map(|note| (note.frequency, note.level))
            .collect();
        Visuals { scope, notes }
    }

    /// Start playing the fart sample; returns false if it isn't loaded
    pub fn play_fart_sample(&mut self, volume: f32) -> bool {
        let Some(fart_sample) = &self.fart_sample else {
            return false;
        };
        let playback = SamplePlayback::new(fart_sample.clone(), self.global_time, volume);
        self.active_sample_playbacks.push(playback);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_adsr_creation() {
        let adsr = Waveform::Natural.adsr();
        assert_eq!(adsr.attack_time, 0.02);
        assert_eq!(adsr.sustain_level, 0.7);
    }

    #[test]
    fn test_fart_sample_loading() {
        use crate::waveforms::Waveform;

        // Test AudioState creation with fart waveform
        let audio_state = AudioState::new(44100.0, Waveform::Fart, 1.0);

        // Should create successfully regardless of whether sample file exists
        assert_eq!(audio_state.sample_rate, 44100.0);
        assert_eq!(audio_state.current_waveform, Waveform::Fart);

        // Test sample playback mechanism
        if audio_state.fart_sample.is_some() {
            // File exists - should be able to trigger sample playback
            println!("Fart sample loaded successfully!");
        } else {
            // File doesn't exist - should fall back to synthetic generation
            println!("Fart sample not found, will use synthetic fallback");
        }

        // Verify sample playback list is initialized empty
        assert_eq!(audio_state.active_sample_playbacks.len(), 0);
    }

    #[test]
    fn test_audio_state_creation() {
        let state = AudioState::new(44100.0, Waveform::Electronic, 1.0);
        assert_eq!(state.sample_rate, 44100.0);
    }

    #[test]
    fn test_note_lifecycle() {
        let mut state = AudioState::new(44100.0, Waveform::Electronic, 1.0);

        // Start note
        state.start_note_with_id("A", 440.0, 0.5);
        assert_eq!(state.active_notes_by_id.len(), 1);

        // Stop note
        state.stop_note_with_id("A");
        // Note should still exist but be in release phase
        assert_eq!(state.active_notes_by_id.len(), 1);
    }

    #[test]
    fn test_rate_limiter() {
        let mut limiter = RateLimiter::new();

        // First press should have full volume
        let vol1 = limiter.record_press_and_get_volume_multiplier("test_key");
        assert_eq!(vol1, 1.0);

        // Rapid second press should have reduced volume (0.7)
        let vol2 = limiter.record_press_and_get_volume_multiplier("test_key");
        assert!((vol2 - 0.7).abs() < 0.01);

        // Different key should start fresh
        let vol_other = limiter.record_press_and_get_volume_multiplier("other_key");
        assert_eq!(vol_other, 1.0);
    }
}

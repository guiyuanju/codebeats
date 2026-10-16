//! Keyboard configuration module
//!
//! This module defines the JSON format of key-to-sound mappings.

use crate::waveforms::Waveform;
use serde::Deserialize;
use std::collections::HashMap;

/// A single key mapping configuration
#[derive(Debug, Clone, Deserialize)]
pub struct KeyMapping {
    /// Musical note (e.g., "C4", "F#5", "Bb3")
    pub note: String,
    /// Volume level (0.0 to 1.0)
    pub volume: f32,
    /// Optional description for the key
    pub description: Option<String>,
}

/// Complete keyboard configuration
#[derive(Debug, Clone, Deserialize)]
pub struct KeyboardConfig {
    /// Version of the configuration format
    pub version: String,
    /// Description of this configuration
    pub description: String,
    /// Default waveform for this configuration
    #[serde(default)]
    pub waveform: Option<String>,
    /// Key mappings - map from key name to sound configuration
    pub mappings: HashMap<String, KeyMapping>,
}

impl KeyboardConfig {
    /// Get the waveform for this configuration, falling back to default if none specified
    pub fn get_waveform(&self) -> Option<Waveform> {
        self.waveform.as_ref().and_then(|w| w.parse().ok())
    }
}

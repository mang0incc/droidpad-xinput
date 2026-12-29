// Copyright (c) 2026 mang0
// Licensed under the MIT License. See LICENSE file in the project root.
use crate::layout::{ControlPadItem, ControlPadLayout};
use crate::protocol::{ButtonState, DpadButton, DpadState, DroidPadMessage};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::net::SocketAddr;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(tag = "kind")]
pub enum Mapping {
    #[default]
    None,
    Button { code: String },
    Axis { code: String },
    BipolarAxis { code: String },
    AxisPair { x: String, y: String },
    Hat { x: String, y: String },
}

#[derive(Debug, Clone, Default)]
pub enum LiveValue {
    #[default]
    Unknown,
    Joystick { x: f32, y: f32 },
    Button { state: String },
    Switch { state: bool },
    Slider { value: f32 },
    Gauge { value: f32 },
    SteeringWheel { angle: f32 },
    Dpad { pressed: Option<String> },
    Gyro { x: f32, y: f32, z: f32 },
    Accel { x: f32, y: f32, z: f32 },
    Mag { x: f32, y: f32, z: f32 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GaugeBinding {
    pub property: String,
    pub factor: f32,
    pub min: f32,
    pub max: f32,
    pub unit: String,
    pub label: String,
    pub manual: bool,
    pub manual_value: f32,
    pub send_normalized: bool,
}

impl Default for GaugeBinding {
    fn default() -> Self {
        Self {
            property: "/instrumentation/airspeed-indicator/indicated-speed-kt".into(),
            factor: 0.514444,
            min: 0.0,
            max: 100.0,
            unit: "m/s".into(),
            label: "IAS".into(),
            manual: false,
            manual_value: 0.0,
            send_normalized: false,
        }
    }
}

pub struct AppState {
    pub layout: Option<ControlPadLayout>,
    pub live: HashMap<String, LiveValue>,
    pub mappings: HashMap<String, Mapping>,
    pub last_messages: VecDeque<String>,
    pub connected_peers: Vec<SocketAddr>,
    pub xinput_ok: bool,
    pub config_path: PathBuf,
    pub highlighted: Option<String>,

    pub fg_enabled: bool,
    pub fg_url: String,
    pub gauge_bindings: HashMap<String, GaugeBinding>,
    pub fg_status: String,
}

impl AppState {
    pub fn new(config_path: PathBuf) -> Self {
        let mut gauge_bindings = HashMap::new();

        gauge_bindings.insert(
            "gauge1".into(),
            GaugeBinding {
                property: "/instrumentation/airspeed-indicator/indicated-speed-kt".into(),
                factor: 0.514444,
                min: 0.0,
                max: 100.0,
                unit: "m/s".into(),
                label: "IAS".into(),
                manual: false,
                manual_value: 0.0,
                send_normalized: false,
            },
        );

        gauge_bindings.insert(
            "gauge2".into(),
            GaugeBinding {
                property: "/instrumentation/vertical-speed-indicator/indicated-speed-fpm".into(),
                factor: 0.00508,
                min: -20.0,
                max: 20.0,
                unit: "m/s".into(),
                label: "VS".into(),
                manual: false,
                manual_value: 0.0,
                send_normalized: false,
            },
        );

        Self {
            layout: None,
            live: HashMap::new(),
            mappings: HashMap::new(),
            last_messages: VecDeque::new(),
            connected_peers: Vec::new(),
            xinput_ok: false,
            config_path,
            highlighted: None,
            fg_enabled: false,
            fg_url: "http://localhost:18080".into(),
            gauge_bindings,
            fg_status: "Kapalı".into(),
        }
    }

    pub fn get_mapping(&self, id: &str) -> Mapping {
        self.mappings.get(id).cloned().unwrap_or_default()
    }

    pub fn find_item(&self, id: &str) -> Option<&ControlPadItem> {
        self.layout
            .as_ref()?
            .controlPadItems
            .iter()
            .find(|i| i.item_identifier == id)
    }

    pub fn load_mappings(&mut self) {
        if let Ok(content) = std::fs::read_to_string(&self.config_path) {
            if let Ok(loaded) = serde_json::from_str::<HashMap<String, Mapping>>(&content) {
                self.mappings = loaded;
            }
        }
    }

    pub fn save_mappings(&self) {
        if let Some(parent) = self.config_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(content) = serde_json::to_string_pretty(&self.mappings) {
            let _ = std::fs::write(&self.config_path, content);
        }
    }

    pub fn push_message(&mut self, msg: String) {
        self.last_messages.push_back(msg);
        while self.last_messages.len() > 50 {
            self.last_messages.pop_front();
        }
    }

    pub fn update_live(&mut self, msg: &DroidPadMessage) {
        match msg {
            DroidPadMessage::JOYSTICK { id, x, y } => {
                self.live.insert(id.clone(), LiveValue::Joystick { x: *x, y: *y });
            }
            DroidPadMessage::BUTTON { id, state } => {
                let s = match state {
                    ButtonState::PRESS => "PRESS",
                    ButtonState::RELEASE => "RELEASE",
                    ButtonState::CLICK => "CLICK",
                };
                self.live.insert(id.clone(), LiveValue::Button { state: s.to_string() });
            }
            DroidPadMessage::SWITCH { id, state } => {
                self.live.insert(id.clone(), LiveValue::Switch { state: *state });
            }
            DroidPadMessage::SLIDER { id, value } => {
                self.live.insert(id.clone(), LiveValue::Slider { value: *value });
            }
            DroidPadMessage::GAUGE { id, value } => {
                self.live.insert(id.clone(), LiveValue::Gauge { value: *value });
            }
            DroidPadMessage::STEERING_WHEEL { id, angle } => {
                self.live.insert(id.clone(), LiveValue::SteeringWheel { angle: *angle });
            }
            DroidPadMessage::DPAD { id, button, state } => {
                let pressed = matches!(state, DpadState::PRESS | DpadState::CLICK);
                let dir = match button {
                    DpadButton::LEFT => "LEFT",
                    DpadButton::RIGHT => "RIGHT",
                    DpadButton::UP => "UP",
                    DpadButton::DOWN => "DOWN",
                };
                self.live.insert(id.clone(), LiveValue::Dpad {
                    pressed: if pressed { Some(dir.to_string()) } else { None },
                });
            }
            DroidPadMessage::GYROSCOPE { x, y, z } => {
                self.live.insert("@GYROSCOPE".into(), LiveValue::Gyro { x: *x, y: *y, z: *z });
            }
            DroidPadMessage::ACCELEROMETER { x, y, z } => {
                self.live.insert("@ACCELEROMETER".into(), LiveValue::Accel { x: *x, y: *y, z: *z });
            }
            DroidPadMessage::MAGNETOMETER { x, y, z } => {
                self.live.insert("@MAGNETOMETER".into(), LiveValue::Mag { x: *x, y: *y, z: *z });
            }
            _ => {}
        }
    }
}
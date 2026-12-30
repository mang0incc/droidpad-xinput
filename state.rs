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
    Orientation {
        pitch_axis: String,
        roll_axis: String,
        yaw_axis: String,
        sensitivity: f32,
        deadzone: f32,
        invert_pitch: bool,
        invert_roll: bool,
        invert_yaw: bool,
    },
}

impl Mapping {
    pub fn default_orientation() -> Self {
        Mapping::Orientation {
            pitch_axis: String::new(),
            roll_axis: String::new(),
            yaw_axis: String::new(),
            sensitivity: 2.0,
            deadzone: 0.02,
            invert_pitch: false,
            invert_roll: false,
            invert_yaw: false,
        }
    }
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
            property: String::new(),
            factor: 1.0,
            min: 0.0,
            max: 100.0,
            unit: String::new(),
            label: String::new(),
            manual: false,
            manual_value: 0.0,
            send_normalized: false,
        }
    }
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
    Orientation { azimuth: f32, pitch: f32, roll: f32 },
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
    pub neutral_quat: (f32, f32, f32, f32),
    pub last_quat: (f32, f32, f32, f32),
    pub gauge_bindings: HashMap<String, GaugeBinding>,
    pub fg_enabled: bool,
    pub fg_url: String,
    pub fg_status: String,
}

impl AppState {
    pub fn new(config_path: PathBuf) -> Self {
        Self {
            layout: None,
            live: HashMap::new(),
            mappings: HashMap::new(),
            last_messages: VecDeque::new(),
            connected_peers: Vec::new(),
            xinput_ok: false,
            config_path,
            highlighted: None,
            neutral_quat: (0.0, 0.0, 0.0, 1.0),
            last_quat: (0.0, 0.0, 0.0, 1.0),
            gauge_bindings: HashMap::new(),
            fg_enabled: false,
            fg_url: "http://localhost:18080".to_string(),
            fg_status: "Kapalı".to_string(),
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

    fn gauge_bindings_path(&self) -> PathBuf {
        self.config_path.with_file_name("gauge_bindings.json")
    }

    pub fn load_mappings(&mut self) {
        if let Ok(content) = std::fs::read_to_string(&self.config_path) {
            if let Ok(loaded) = serde_json::from_str::<HashMap<String, Mapping>>(&content) {
                self.mappings = loaded;
            }
        }
        let gb_path = self.gauge_bindings_path();
        if let Ok(content) = std::fs::read_to_string(&gb_path) {
            if let Ok(loaded) = serde_json::from_str::<HashMap<String, GaugeBinding>>(&content) {
                self.gauge_bindings = loaded;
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
        let gb_path = self.gauge_bindings_path();
        if let Ok(content) = serde_json::to_string_pretty(&self.gauge_bindings) {
            let _ = std::fs::write(&gb_path, content);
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
            DroidPadMessage::ROTATION_VECTOR { x, y, z, w } => {
                self.last_quat = (*x, *y, *z, *w);
                let (az, p, r) = quat_to_euler(*x, *y, *z, *w);
                self.live.insert(
                    "@ORIENTATION".into(),
                    LiveValue::Orientation { azimuth: az, pitch: p, roll: r },
                );
            }
            _ => {}
        }
    }
}

pub fn quat_to_euler(x: f32, y: f32, z: f32, w: f32) -> (f32, f32, f32) {
    let n = (x * x + y * y + z * z + w * w).sqrt();
    let (x, y, z, w) = if n > 1e-6 {
        (x / n, y / n, z / n, w / n)
    } else {
        (0.0, 0.0, 0.0, 1.0)
    };

    let azimuth = (2.0 * (x * y - w * z)).atan2(1.0 - 2.0 * (x * x + z * z));
    let pitch = (-2.0 * (y * z + w * x)).clamp(-1.0, 1.0).asin();
    let roll = (-2.0 * (x * z - w * y)).atan2(1.0 - 2.0 * (x * x + y * y));
    (azimuth, pitch, roll)
}

pub fn quat_mul(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> (f32, f32, f32, f32) {
    let (ax, ay, az, aw) = a;
    let (bx, by, bz, bw) = b;
    (
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by - az * bz,
    )
}

pub fn quat_conj(q: (f32, f32, f32, f32)) -> (f32, f32, f32, f32) {
    (-q.0, -q.1, -q.2, q.3)
}
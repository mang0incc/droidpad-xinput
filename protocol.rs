#![allow(non_camel_case_types)]
#![allow(dead_code)]

use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(tag = "type")]
pub enum DroidPadMessage {
    JOYSTICK { id: String, x: f32, y: f32 },
    BUTTON { id: String, state: ButtonState },
    SLIDER { id: String, value: f32 },
    DPAD { id: String, button: DpadButton, state: DpadState },
    STEERING_WHEEL { id: String, angle: f32 },
    SWITCH { id: String, state: bool },
    LED { id: String, state: LedState },
    GAUGE { id: String, value: f32 },
    LOG { message: String },
    GYROSCOPE { x: f32, y: f32, z: f32 },
    ACCELEROMETER { x: f32, y: f32, z: f32 },
    MAGNETOMETER { x: f32, y: f32, z: f32 },
    ROTATION_VECTOR { x: f32, y: f32, z: f32, w: f32 },
    LAYOUT { layout: serde_json::Value },
    REQUEST_LAYOUT,
    #[serde(other)]
    Unknown,
}

impl DroidPadMessage {
    pub fn is_sensor(&self) -> bool {
        matches!(
            self,
            DroidPadMessage::GYROSCOPE { .. }
                | DroidPadMessage::ACCELEROMETER { .. }
                | DroidPadMessage::MAGNETOMETER { .. }
                | DroidPadMessage::ROTATION_VECTOR { .. }
        )
    }

    pub fn is_logged(&self) -> bool {
        if matches!(
            self,
            DroidPadMessage::LAYOUT { .. } | DroidPadMessage::REQUEST_LAYOUT
        ) {
            return false;
        }
        !self.is_sensor()
    }

    pub fn needs_dispatch(&self) -> bool {
        if matches!(
            self,
            DroidPadMessage::LAYOUT { .. } | DroidPadMessage::REQUEST_LAYOUT
        ) {
            return false;
        }
        !self.is_sensor() || matches!(self, DroidPadMessage::ROTATION_VECTOR { .. })
    }
}

#[derive(Debug, Deserialize, PartialEq, Clone)]
pub enum ButtonState { PRESS, RELEASE, CLICK }

#[derive(Debug, Deserialize, PartialEq, Clone)]
pub enum DpadButton { LEFT, RIGHT, UP, DOWN }

#[derive(Debug, Deserialize, PartialEq, Clone)]
pub enum DpadState { PRESS, RELEASE, CLICK }

#[derive(Debug, Deserialize, PartialEq, Clone)]
pub enum LedState { ON, OFF, BLINK }
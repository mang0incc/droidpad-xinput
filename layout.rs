// Copyright (c) 2026 mang0
// Licensed under the MIT License. See LICENSE file in the project root.
use serde::Deserialize;

pub const DEFAULT_SLIDER_MAX: f32 = 10.0;
pub const DEFAULT_GAUGE_MAX: f32 = 100.0;

#[derive(Debug, Clone, Deserialize)]
pub struct ControlPadLayout {
    pub controlPad: ControlPadInfo,
    #[serde(default)]
    pub controlPadItems: Vec<ControlPadItem>,
    #[serde(default)]
    pub connectionConfig: Option<ConnectionConfig>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ControlPadInfo {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub orientation: String,
    #[serde(default)]
    pub width: f32,
    #[serde(default)]
    pub height: f32,
}

fn default_scale() -> f32 { 1.0 }

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ControlPadItem {
    #[serde(default)]
    pub item_identifier: String,
    #[serde(default)]
    pub control_pad_id: i32,
    #[serde(default)]
    pub offset_x: f32,
    #[serde(default)]
    pub offset_y: f32,
    #[serde(default = "default_scale")]
    pub scale: f32,
    #[serde(default)]
    pub rotation: f32,
    #[serde(default)]
    pub item_type: String,
    #[serde(default)]
    pub properties: Option<String>,
}

impl ControlPadItem {
    pub fn parsed_properties(&self) -> ItemProperties {
        match &self.properties {
            Some(s) if !s.is_empty() => serde_json::from_str(s).unwrap_or_default(),
            _ => ItemProperties::default(),
        }
    }
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct ItemProperties {
    #[serde(default)]
    pub showCoordinates: bool,
    #[serde(default)]
    pub showValues: bool,
    #[serde(default)]
    pub steps: Option<i32>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionConfig {
    #[serde(default)]
    pub control_pad_id: i32,
    #[serde(default)]
    pub connection_type: String,
    #[serde(default)]
    pub config_json: Option<String>,
}
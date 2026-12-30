// Copyright (c) 2026 mang0
// Licensed under the MIT License. See LICENSE file in the project root.
use anyhow::{Context, Result};
use evdev::{
    uinput::VirtualDevice, AbsInfo, AbsoluteAxisCode, AttributeSet, BusType, EventType,
    InputEvent, InputId, KeyCode, UinputAbsSetup,
};
use tracing::info;

pub struct VirtualGamepad {
    device: VirtualDevice,
}

impl VirtualGamepad {
    pub fn new() -> Result<Self> {
        let mut keys = AttributeSet::<KeyCode>::new();
        for key in [
            KeyCode::BTN_SOUTH, KeyCode::BTN_EAST, KeyCode::BTN_NORTH, KeyCode::BTN_WEST,
            KeyCode::BTN_TL, KeyCode::BTN_TR, KeyCode::BTN_SELECT, KeyCode::BTN_START,
            KeyCode::BTN_MODE, KeyCode::BTN_THUMBL, KeyCode::BTN_THUMBR,
        ] {
            keys.insert(key);
        }

        let abs_range = AbsInfo::new(0, -32768, 32767, 0, 0, 0);
        let hat_range = AbsInfo::new(0, -1, 1, 0, 0, 0);

        let device = VirtualDevice::builder()?
            .name("Microsoft X-Box 360 pad")
            .input_id(InputId::new(BusType::BUS_USB, 0x045e, 0x028e, 0x0110))
            .with_keys(&keys)?
            .with_absolute_axis(&UinputAbsSetup::new(AbsoluteAxisCode::ABS_X, abs_range))?
            .with_absolute_axis(&UinputAbsSetup::new(AbsoluteAxisCode::ABS_Y, abs_range))?
            .with_absolute_axis(&UinputAbsSetup::new(AbsoluteAxisCode::ABS_RX, abs_range))?
            .with_absolute_axis(&UinputAbsSetup::new(AbsoluteAxisCode::ABS_RY, abs_range))?
            .with_absolute_axis(&UinputAbsSetup::new(AbsoluteAxisCode::ABS_Z, abs_range))?
            .with_absolute_axis(&UinputAbsSetup::new(AbsoluteAxisCode::ABS_RZ, abs_range))?
            .with_absolute_axis(&UinputAbsSetup::new(AbsoluteAxisCode::ABS_HAT0X, hat_range))?
            .with_absolute_axis(&UinputAbsSetup::new(AbsoluteAxisCode::ABS_HAT0Y, hat_range))?
            .build()
            .context("Xbox 360 sanal kolu oluşturulamadı")?;

        info!("Sanal Xbox 360 kolu oluşturuldu (045e:028e)");
        Ok(Self { device })
    }

    pub fn emit_button_code(&mut self, code_name: &str, pressed: bool) -> Result<()> {
        if let Some(code) = button_code_by_name(code_name) {
            self.device.emit(&[InputEvent::new(
                EventType::KEY.0, code, if pressed { 1 } else { 0 },
            )])?;
        }
        Ok(())
    }

    pub fn emit_axis_code(&mut self, code_name: &str, raw_value: i32) -> Result<()> {
        if let Some(code) = axis_code_by_name(code_name) {
            self.device.emit(&[InputEvent::new(
                EventType::ABSOLUTE.0, code, raw_value,
            )])?;
        }
        Ok(())
    }
}

pub fn button_code_by_name(name: &str) -> Option<u16> {
    Some(match name {
        "BTN_SOUTH" | "A" => KeyCode::BTN_SOUTH.0,
        "BTN_EAST" | "B" => KeyCode::BTN_EAST.0,
        "BTN_NORTH" | "Y" => KeyCode::BTN_NORTH.0,
        "BTN_WEST" | "X" => KeyCode::BTN_WEST.0,
        "BTN_TL" | "LB" => KeyCode::BTN_TL.0,
        "BTN_TR" | "RB" => KeyCode::BTN_TR.0,
        "BTN_SELECT" | "BACK" => KeyCode::BTN_SELECT.0,
        "BTN_START" | "START" => KeyCode::BTN_START.0,
        "BTN_MODE" | "GUIDE" => KeyCode::BTN_MODE.0,
        "BTN_THUMBL" | "L3" => KeyCode::BTN_THUMBL.0,
        "BTN_THUMBR" | "R3" => KeyCode::BTN_THUMBR.0,
        _ => return None,
    })
}

pub fn axis_code_by_name(name: &str) -> Option<u16> {
    Some(match name {
        "ABS_X" => AbsoluteAxisCode::ABS_X.0,
        "ABS_Y" => AbsoluteAxisCode::ABS_Y.0,
        "ABS_RX" => AbsoluteAxisCode::ABS_RX.0,
        "ABS_RY" => AbsoluteAxisCode::ABS_RY.0,
        "ABS_Z" => AbsoluteAxisCode::ABS_Z.0,
        "ABS_RZ" => AbsoluteAxisCode::ABS_RZ.0,
        "ABS_HAT0X" => AbsoluteAxisCode::ABS_HAT0X.0,
        "ABS_HAT0Y" => AbsoluteAxisCode::ABS_HAT0Y.0,
        _ => return None,
    })
}
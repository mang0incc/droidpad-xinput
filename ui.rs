// Copyright (c) 2026 mang0
// Licensed under the MIT License. See LICENSE file in the project root.
use crate::layout::{ControlPadItem, ControlPadLayout, DEFAULT_GAUGE_MAX, DEFAULT_SLIDER_MAX};
use crate::state::{GaugeBinding, LiveValue, Mapping};
use crate::Shared;
use eframe::egui;
use egui::{Color32, Pos2, Rect, Stroke, Vec2};
use std::collections::HashMap;
use std::f32::consts::PI;
use std::sync::Arc;

pub struct DroidPadApp {
    pub shared: Arc<Shared>,
    manual_send: HashMap<String, f32>,
}

impl DroidPadApp {
    pub fn new(shared: Arc<Shared>) -> Self {
        Self {
            shared,
            manual_send: HashMap::new(),
        }
    }

    fn open_layout(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("JSON", &["json"])
            .pick_file()
        {
            match std::fs::read_to_string(&path)
                .map_err(|e| e.to_string())
                .and_then(|s| {
                    serde_json::from_str::<ControlPadLayout>(&s).map_err(|e| e.to_string())
                })
            {
                Ok(layout) => {
                    let gauge_ids: std::collections::HashSet<String> = layout
                        .controlPadItems
                        .iter()
                        .filter(|i| i.item_type == "GAUGE")
                        .map(|i| i.item_identifier.clone())
                        .collect();
                    let mut state = self.shared.state.lock().unwrap();
                    state.gauge_bindings.retain(|k, _| gauge_ids.contains(k));
                    state.layout = Some(layout);
                    state.live.clear();
                    state.highlighted = None;
                }
                Err(e) => eprintln!("Layout yüklenemedi: {}", e),
            }
        }
    }

    fn show_canvas(&mut self, ui: &mut egui::Ui) {
        let (layout_info, items, live_values, current_highlight, gauge_bindings) = {
            let state = self.shared.state.lock().unwrap();
            let Some(layout) = &state.layout else {
                ui.centered_and_justified(|ui| {
                    ui.label("Layout yüklü değil. 'Layout Aç' butonuna bas.");
                });
                return;
            };
            (
                layout.controlPad.clone(),
                layout.controlPadItems.clone(),
                state.live.clone(),
                state.highlighted.clone(),
                state.gauge_bindings.clone(),
            )
        };

        let available = ui.available_size();
        let aspect = layout_info.width / layout_info.height;
        let (cw, ch) = if available.x / available.y > aspect {
            (available.y * aspect, available.y)
        } else {
            (available.x, available.x / aspect)
        };
        let scale = cw / layout_info.width;

        let canvas_rect = Rect::from_min_size(
            Pos2::new(
                ui.cursor().min.x + (available.x - cw) / 2.0,
                ui.cursor().min.y,
            ),
            Vec2::new(cw, ch),
        );

        let painter = ui.painter_at(canvas_rect);
        painter.rect_filled(canvas_rect, 0.0, Color32::from_rgb(20, 20, 25));
        painter.rect_stroke(
            canvas_rect,
            0.0,
            Stroke::new(1.0, Color32::from_gray(60)),
        );

        let mut new_highlight: Option<String> = None;

        for (idx, item) in items.iter().enumerate() {
            let rect = compute_widget_rect(canvas_rect, scale, item);

            let live = live_values
                .get(&item.item_identifier)
                .cloned()
                .unwrap_or_default();
            let is_highlighted =
                current_highlight.as_deref() == Some(item.item_identifier.as_str());

            let response = ui.interact(
                rect,
                ui.make_persistent_id((idx, &item.item_identifier)),
                egui::Sense::click(),
            );
            if response.clicked() {
                new_highlight = Some(item.item_identifier.clone());
            }

            draw_widget(
                &painter,
                rect,
                item,
                &live,
                is_highlighted || response.hovered(),
                gauge_bindings.get(&item.item_identifier),
            );
        }

        if let Some(id) = new_highlight {
            self.shared.state.lock().unwrap().highlighted = Some(id);
        }

        ui.allocate_space(Vec2::new(cw, ch));
    }

    fn show_fg_panel(&mut self, ui: &mut egui::Ui) {
        let (mut enabled, mut url, mut bindings, status) = {
            let st = self.shared.state.lock().unwrap();
            (
                st.fg_enabled,
                st.fg_url.clone(),
                st.gauge_bindings.clone(),
                st.fg_status.clone(),
            )
        };

        ui.horizontal(|ui| {
            ui.checkbox(&mut enabled, "FlightGear telemetrisi");
            ui.colored_label(
                if status == "OK" {
                    Color32::GREEN
                } else {
                    Color32::YELLOW
                },
                &status,
            );
        });

        ui.horizontal(|ui| {
            ui.label("FG URL:");
            ui.add(egui::TextEdit::singleline(&mut url).desired_width(220.0));
        });

        let mut changed_bindings = false;
        let mut manual_messages: Vec<String> = Vec::new();

        let mut ids: Vec<String> = {
            let st = self.shared.state.lock().unwrap();
            st.layout
                .as_ref()
                .map(|l| {
                    l.controlPadItems
                        .iter()
                        .filter(|i| i.item_type == "GAUGE")
                        .map(|i| i.item_identifier.clone())
                        .collect()
                })
                .unwrap_or_default()
        };
        ids.sort();

        let presets = gauge_presets();

        for id in &ids {
            let binding = bindings
                .entry(id.clone())
                .or_insert_with(GaugeBinding::default);

            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.strong(id);
                    if ui.checkbox(&mut binding.manual, "Manuel").changed() {
                        changed_bindings = true;
                    }
                });

                let current_label = presets
                    .iter()
                    .find(|(_, p)| {
                        p.property == binding.property
                            && (p.factor - binding.factor).abs() < 1e-4
                            && (p.min - binding.min).abs() < 1e-3
                            && (p.max - binding.max).abs() < 1e-3
                    })
                    .map(|(name, _)| *name)
                    .unwrap_or("Özel");

                egui::ComboBox::from_id_salt((id, "preset"))
                    .selected_text(current_label)
                    .show_ui(ui, |ui| {
                        for (name, preset) in &presets {
                            if ui.selectable_label(current_label == *name, *name).clicked() {
                                binding.property = preset.property.clone();
                                binding.factor = preset.factor;
                                binding.min = preset.min;
                                binding.max = preset.max;
                                binding.unit = preset.unit.clone();
                                binding.label = preset.label.clone();
                                binding.send_normalized = preset.send_normalized;
                                changed_bindings = true;
                            }
                        }
                    });

                if binding.manual {
                    let mut v = *self
                        .manual_send
                        .get(id)
                        .unwrap_or(&binding.manual_value);
                    if ui
                        .add(
                            egui::Slider::new(&mut v, binding.min..=binding.max)
                                .text(format!("{} ({})", binding.label, binding.unit)),
                        )
                        .changed()
                    {
                        binding.manual_value = v;
                        self.manual_send.insert(id.clone(), v);
                        changed_bindings = true;

                        let send_val = if binding.send_normalized {
                            let span = (binding.max - binding.min).max(1e-6);
                            ((v - binding.min) / span * 100.0).clamp(0.0, 100.0)
                        } else {
                            v
                        };
                        manual_messages.push(
                            serde_json::json!({"id": id, "type": "GAUGE", "value": send_val})
                                .to_string(),
                        );
                    }
                } else {
                    ui.label("Property:");
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut binding.property)
                                .desired_width(320.0),
                        )
                        .changed()
                    {
                        changed_bindings = true;
                    }
                    ui.horizontal(|ui| {
                        ui.label("Çarpan:");
                        if ui
                            .add(egui::DragValue::new(&mut binding.factor).speed(0.0001))
                            .changed()
                        {
                            changed_bindings = true;
                        }
                        ui.label("Min:");
                        if ui
                            .add(egui::DragValue::new(&mut binding.min).speed(1.0))
                            .changed()
                        {
                            changed_bindings = true;
                        }
                        ui.label("Max:");
                        if ui
                            .add(egui::DragValue::new(&mut binding.max).speed(1.0))
                            .changed()
                        {
                            changed_bindings = true;
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label("Etiket:");
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut binding.label)
                                    .desired_width(60.0),
                            )
                            .changed()
                        {
                            changed_bindings = true;
                        }
                        ui.label("Birim:");
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut binding.unit)
                                    .desired_width(60.0),
                            )
                            .changed()
                        {
                            changed_bindings = true;
                        }
                        if ui
                            .checkbox(
                                &mut binding.send_normalized,
                                "Telefona 0-100 normalize gönder",
                            )
                            .changed()
                        {
                            changed_bindings = true;
                        }
                    });
                }
            });
        }

        {
            let mut st = self.shared.state.lock().unwrap();
            st.fg_enabled = enabled;
            st.fg_url = url;
            st.gauge_bindings = bindings;
            if changed_bindings {
                st.save_mappings();
            }
        }

        for msg in manual_messages {
            let _ = self.shared.ws_tx.send(msg);
        }
    }

    fn show_mapping_panel(&mut self, ui: &mut egui::Ui) {
        let (items, live_values, current_mappings) = {
            let state = self.shared.state.lock().unwrap();
            let Some(layout) = &state.layout else {
                ui.label("Layout yüklü değil");
                return;
            };
            (
                layout.controlPadItems.clone(),
                state.live.clone(),
                state.mappings.clone(),
            )
        };

        let mut new_mappings: Vec<(String, Mapping)> = Vec::new();

        let mut counts: HashMap<&String, usize> = HashMap::new();
        for item in &items {
            *counts.entry(&item.item_identifier).or_insert(0) += 1;
        }
        if counts.values().any(|&c| c > 1) {
            ui.colored_label(
                Color32::from_rgb(255, 200, 0),
                "⚠ Bazı itemIdentifier'lar aynı. Aynı id'ler aynı eşlemeyi paylaşır; DroidPad'de isimlerini değiştir.",
            );
            ui.separator();
        }

        ui.horizontal(|ui| {
            if ui.button("Otomatik Eşle").clicked() {
                for item in &items {
                    if let Some(m) = auto_mapping_for_item(item) {
                        new_mappings.push((item.item_identifier.clone(), m));
                    }
                }
            }
            if ui.button("Tümünü Temizle").clicked() {
                for item in &items {
                    new_mappings.push((item.item_identifier.clone(), Mapping::None));
                }
            }
        });
        ui.separator();

        for (idx, item) in items.iter().enumerate() {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.strong(&item.item_type);
                    ui.label(format!("#{} (satır {})", item.control_pad_id, idx));
                });
                ui.monospace(&item.item_identifier);

                let live = live_values.get(&item.item_identifier);
                ui.label(format_live(live));

                if item.item_type == "GAUGE" {
                    ui.label("FlightGear panelinden ayarlanır");
                    return;
                }

                let current = current_mappings
                    .get(&item.item_identifier)
                    .cloned()
                    .unwrap_or_default();
                let options = mapping_options_for_type(&item.item_type);

                let mut selected = current.clone();
                egui::ComboBox::from_id_salt((idx, &item.item_identifier))
                    .selected_text(mapping_to_label(&current))
                    .show_ui(ui, |ui| {
                        for (opt_label, opt_mapping) in &options {
                            if ui
                                .selectable_label(selected == *opt_mapping, *opt_label)
                                .clicked()
                            {
                                selected = opt_mapping.clone();
                            }
                        }
                    });

                if selected != current {
                    new_mappings.push((item.item_identifier.clone(), selected));
                }
            });
        }

        if !new_mappings.is_empty() {
            let mut state = self.shared.state.lock().unwrap();
            for (id, m) in new_mappings {
                state.mappings.insert(id, m);
            }
            state.save_mappings();
        }
    }
}

impl eframe::App for DroidPadApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.button("📂 Layout Aç").clicked() {
                    self.open_layout();
                }
                if ui.button("Telefondan Layout Çek(deneysel)").clicked() {
                    let _ = self.shared.ws_tx.send(r#"{"type":"REQUEST_LAYOUT"}"#.to_string());
                }
                if ui.button("💾 Mapping Kaydet").clicked() {
                    self.shared.state.lock().unwrap().save_mappings();
                }
                if ui.button("🔄 Mapping Yükle").clicked() {
                    self.shared.state.lock().unwrap().load_mappings();
                }
                ui.separator();
                let state = self.shared.state.lock().unwrap();
                ui.label(format!("Bağlı istemci: {}", state.connected_peers.len()));
                if state.xinput_ok {
                    ui.colored_label(Color32::GREEN, "XInput: ✓");
                } else {
                    ui.colored_label(Color32::RED, "XInput: ✗");
                }
                if let Some(LiveValue::Gyro { x, y, z }) = state.live.get("@GYROSCOPE") {
                    ui.separator();
                    ui.label(format!("Gyro: {:.3}, {:.3}, {:.3}", x, y, z));
                }
            });
        });

        egui::SidePanel::right("right").min_width(340.0).show(ctx, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    egui::CollapsingHeader::new("FlightGear Göstergeleri")
                        .default_open(true)
                        .show(ui, |ui| {
                            self.show_fg_panel(ui);
                        });
                    ui.separator();
                    ui.heading("Widgetlar ve Eşlemeler");
                    ui.separator();
                    self.show_mapping_panel(ui);
                });
        });

        egui::TopBottomPanel::bottom("log")
            .resizable(true)
            .min_height(80.0)
            .show(ctx, |ui| {
                ui.heading("Son JSON Mesajları (sensörler hariç)");
                ui.separator();
                egui::ScrollArea::vertical()
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        let state = self.shared.state.lock().unwrap();
                        for msg in &state.last_messages {
                            ui.monospace(msg);
                        }
                    });
            });

        egui::CentralPanel::default().show(ctx, |ui| {
            self.show_canvas(ui);
        });

        ctx.request_repaint_after(std::time::Duration::from_millis(50));
    }
}


fn gauge_presets() -> Vec<(&'static str, GaugeBinding)> {
    let make = |property: &str, factor: f32, min: f32, max: f32, unit: &str, label: &str| {
        GaugeBinding {
            property: property.into(),
            factor,
            min,
            max,
            unit: unit.into(),
            label: label.into(),
            manual: false,
            manual_value: 0.0,
            send_normalized: false,
        }
    };

    vec![
        (
            "IAS (m/s)",
            make(
                "/instrumentation/airspeed-indicator/indicated-speed-kt",
                0.514444,
                0.0,
                100.0,
                "m/s",
                "IAS",
            ),
        ),
        (
            "IAS (km/h)",
            make(
                "/instrumentation/airspeed-indicator/indicated-speed-kt",
                1.852,
                0.0,
                360.0,
                "km/h",
                "IAS",
            ),
        ),
        (
            "IAS (kt)",
            make(
                "/instrumentation/airspeed-indicator/indicated-speed-kt",
                1.0,
                0.0,
                200.0,
                "kt",
                "IAS",
            ),
        ),
        (
            "ALT (m)",
            make(
                "/position/altitude-ft",
                0.3048,
                0.0,
                3000.0,
                "m",
                "ALT",
            ),
        ),
        (
            "ALT (ft)",
            make("/position/altitude-ft", 1.0, 0.0, 10000.0, "ft", "ALT"),
        ),
        (
            "HDG (°)",
            make(
                "/instrumentation/heading-indicator/indicated-heading-deg",
                1.0,
                0.0,
                360.0,
                "°",
                "HDG",
            ),
        ),
        (
            "VS (m/s)",
            make(
                "/instrumentation/vertical-speed-indicator/indicated-speed-fpm",
                0.00508,
                -20.0,
                20.0,
                "m/s",
                "VS",
            ),
        ),
        (
            "VS (fpm)",
            make(
                "/instrumentation/vertical-speed-indicator/indicated-speed-fpm",
                1.0,
                -2000.0,
                2000.0,
                "fpm",
                "VS",
            ),
        ),
        (
            "RPM",
            make("/engines/engine[0]/rpm", 1.0, 0.0, 3000.0, "RPM", "RPM"),
        ),
    ]
}

fn widget_size(item_type: &str, scale: f32) -> (f32, f32) {
    let (w, h) = match item_type {
        "JOYSTICK" => (200.0, 200.0),
        "BUTTON" => (140.0, 140.0),
        "SWITCH" => (100.0, 50.0),
        "SLIDER" => (300.0, 60.0),
        "STEP_SLIDER" => (300.0, 60.0),
        "GAUGE" => (200.0, 200.0),
        "DPAD" => (200.0, 200.0),
        "STEERING_WHEEL" => (250.0, 250.0),
        "LED" => (50.0, 50.0),
        _ => (100.0, 100.0),
    };
    (w * scale, h * scale)
}

fn compute_widget_rect(canvas_rect: Rect, canvas_scale: f32, item: &ControlPadItem) -> Rect {
    let (base_w, base_h) = widget_size(&item.item_type, item.scale);
    let rotated = item.rotation.abs() > 45.0;
    let (vis_w, vis_h) = if rotated {
        (base_h, base_w)
    } else {
        (base_w, base_h)
    };

    let cx = item.offset_x + base_w / 2.0;
    let cy = item.offset_y + base_h / 2.0;

    let screen_cx = canvas_rect.min.x + cx * canvas_scale;
    let screen_cy = canvas_rect.min.y + cy * canvas_scale;
    let screen_w = vis_w * canvas_scale;
    let screen_h = vis_h * canvas_scale;

    Rect::from_center_size(
        Pos2::new(screen_cx, screen_cy),
        Vec2::new(screen_w, screen_h),
    )
}

fn auto_mapping_for_item(item: &ControlPadItem) -> Option<Mapping> {
    let id = item.item_identifier.to_lowercase();
    match item.item_type.as_str() {
        "JOYSTICK" => Some(Mapping::AxisPair {
            x: "ABS_X".into(),
            y: "ABS_Y".into(),
        }),
        "DPAD" => Some(Mapping::Hat {
            x: "ABS_HAT0X".into(),
            y: "ABS_HAT0Y".into(),
        }),
        "STEERING_WHEEL" => Some(Mapping::Axis {
            code: "ABS_RX".into(),
        }),
        _ => {
            let code = match id.as_str() {
                "a" | "btn_south" => "BTN_SOUTH",
                "b" | "btn_east" => "BTN_EAST",
                "x" | "btn_west" => "BTN_WEST",
                "y" | "btn_north" => "BTN_NORTH",
                "lb" | "btn_tl" => "BTN_TL",
                "rb" | "btn_tr" => "BTN_TR",
                "back" | "select" | "btn_select" => "BTN_SELECT",
                "start" | "btn_start" => "BTN_START",
                "guide" | "mode" | "btn_mode" => "BTN_MODE",
                "l3" | "btn_thumbl" => "BTN_THUMBL",
                "r3" | "btn_thumbr" => "BTN_THUMBR",
                _ => return None,
            };
            Some(Mapping::Button {
                code: code.into(),
            })
        }
    }
}

fn draw_widget(
    painter: &egui::Painter,
    rect: Rect,
    item: &ControlPadItem,
    live: &LiveValue,
    highlighted: bool,
    gauge_binding: Option<&GaugeBinding>,
) {
    let color = if highlighted {
        Color32::from_rgb(100, 150, 255)
    } else {
        Color32::from_rgb(120, 120, 140)
    };

    match item.item_type.as_str() {
        "JOYSTICK" => draw_joystick(painter, rect, live, color),
        "BUTTON" => draw_button(painter, rect, live, color),
        "SWITCH" => draw_switch(painter, rect, live, color),
        "SLIDER" => draw_slider(painter, rect, live, color),
        "STEP_SLIDER" => draw_step_slider(painter, rect, live, color, item),
        "GAUGE" => draw_gauge(painter, rect, live, color, gauge_binding),
        "DPAD" => draw_dpad(painter, rect, live, color),
        "STEERING_WHEEL" => draw_steering_wheel(painter, rect, live, color),
        "LED" => draw_led(painter, rect, color),
        _ => {
            painter.rect_stroke(rect, 0.0, Stroke::new(1.0, color));
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                &item.item_identifier,
                egui::FontId::default(),
                color,
            );
        }
    }
}

fn draw_joystick(painter: &egui::Painter, rect: Rect, live: &LiveValue, color: Color32) {
    let center = rect.center();
    let r = rect.width().min(rect.height()) / 2.0;
    painter.circle_filled(center, r, Color32::from_rgba_unmultiplied(50, 50, 70, 200));
    painter.circle_stroke(center, r, Stroke::new(2.0, color));

    let (x, y) = match live {
        LiveValue::Joystick { x, y } => (*x, *y),
        _ => (0.0, 0.0),
    };
    let dot = Pos2::new(center.x + x * r * 0.7, center.y - y * r * 0.7);
    painter.circle_filled(dot, r * 0.15, Color32::from_rgb(100, 200, 255));
}

fn draw_button(painter: &egui::Painter, rect: Rect, live: &LiveValue, color: Color32) {
    let center = rect.center();
    let r = rect.width().min(rect.height()) / 2.0;
    let pressed = matches!(live, LiveValue::Button { state } if state == "PRESS" || state == "CLICK");
    let fill = if pressed {
        Color32::from_rgb(100, 200, 100)
    } else {
        Color32::from_rgb(50, 50, 70)
    };
    painter.circle_filled(center, r, fill);
    painter.circle_stroke(center, r, Stroke::new(2.0, color));
}

fn draw_switch(painter: &egui::Painter, rect: Rect, live: &LiveValue, color: Color32) {
    let on = matches!(live, LiveValue::Switch { state: true });
    let fill = if on {
        Color32::from_rgb(100, 200, 100)
    } else {
        Color32::from_rgb(50, 50, 70)
    };
    painter.rect_filled(rect, 8.0, fill);
    painter.rect_stroke(rect, 8.0, Stroke::new(2.0, color));
}

fn draw_slider(painter: &egui::Painter, rect: Rect, live: &LiveValue, color: Color32) {
    let raw = match live {
        LiveValue::Slider { value } => *value,
        _ => 0.0,
    };
    let fill = (raw / DEFAULT_SLIDER_MAX).clamp(0.0, 1.0);
    painter.rect_filled(rect, 4.0, Color32::from_rgb(40, 40, 55));

    let horizontal = rect.width() >= rect.height();
    let fill_rect = if horizontal {
        Rect::from_min_size(rect.min, Vec2::new(rect.width() * fill, rect.height()))
    } else {
        Rect::from_min_size(rect.min, Vec2::new(rect.width(), rect.height() * fill))
    };
    painter.rect_filled(fill_rect, 4.0, Color32::from_rgb(80, 150, 220));
    painter.rect_stroke(rect, 4.0, Stroke::new(2.0, color));
}

fn draw_step_slider(
    painter: &egui::Painter,
    rect: Rect,
    live: &LiveValue,
    color: Color32,
    item: &ControlPadItem,
) {
    let raw = match live {
        LiveValue::Slider { value } => *value,
        _ => 0.0,
    };
    let steps = item.parsed_properties().steps.unwrap_or(20).max(1) as f32;
    let fill = (raw / steps).clamp(0.0, 1.0);

    painter.rect_filled(rect, 4.0, Color32::from_rgb(40, 40, 55));

    let horizontal = rect.width() >= rect.height();
    let fill_rect = if horizontal {
        Rect::from_min_size(rect.min, Vec2::new(rect.width() * fill, rect.height()))
    } else {
        Rect::from_min_size(rect.min, Vec2::new(rect.width(), rect.height() * fill))
    };
    painter.rect_filled(fill_rect, 4.0, Color32::from_rgb(80, 150, 220));
    painter.rect_stroke(rect, 4.0, Stroke::new(2.0, color));

    for i in 1..(steps as i32) {
        let t = i as f32 / steps;
        if horizontal {
            let x = rect.min.x + rect.width() * t;
            painter.line_segment(
                [Pos2::new(x, rect.min.y), Pos2::new(x, rect.max.y)],
                Stroke::new(1.0, Color32::from_gray(80)),
            );
        } else {
            let y = rect.min.y + rect.height() * t;
            painter.line_segment(
                [Pos2::new(rect.min.x, y), Pos2::new(rect.max.x, y)],
                Stroke::new(1.0, Color32::from_gray(80)),
            );
        }
    }
}

fn draw_gauge(
    painter: &egui::Painter,
    rect: Rect,
    live: &LiveValue,
    color: Color32,
    binding: Option<&GaugeBinding>,
) {
    let center = rect.center();
    let r = rect.width().min(rect.height()) / 2.0;

    let (min, max, unit, label) = match binding {
        Some(b) => (b.min, b.max, b.unit.as_str(), b.label.as_str()),
        None => (0.0, DEFAULT_GAUGE_MAX, "m/s", "GAUGE"),
    };
    let span = (max - min).max(1e-6);

    painter.circle_filled(center, r, Color32::from_rgb(30, 34, 40));
    painter.circle_stroke(center, r, Stroke::new(2.5, Color32::from_rgb(180, 170, 100)));

    let v = match live {
        LiveValue::Gauge { value } => *value,
        _ => min,
    };
    let frac = ((v - min) / span).clamp(0.0, 1.0);

    let start_angle = -PI * 1.25;
    let sweep = PI * 1.5;

    let ticks: Vec<f32> = if min < 0.0 && max > 0.0 {
        vec![min, min / 2.0, 0.0, max / 2.0, max]
    } else {
        vec![
            min,
            min + span * 0.25,
            min + span * 0.5,
            min + span * 0.75,
            max,
        ]
    };

    let decimals = if span < 10.0 { 1 } else { 0 };
    for val in ticks {
        let t = (val - min) / span;
        let ang = start_angle + sweep * t;
        let dir = Vec2::new(ang.cos(), ang.sin());

        let outer = center + dir * r * 0.92;
        let inner = center + dir * r * 0.78;
        painter.line_segment([inner, outer], Stroke::new(2.0, Color32::from_gray(180)));

        let label_pos = center + dir * r * 0.62;
        painter.text(
            label_pos,
            egui::Align2::CENTER_CENTER,
            format!("{:.*}", decimals, val),
            egui::FontId::proportional(r * 0.11),
            Color32::from_gray(200),
        );
    }

    let needle_angle = start_angle + sweep * frac;
    let needle_dir = Vec2::new(needle_angle.cos(), needle_angle.sin());
    let needle_end = center + needle_dir * r * 0.75;
    painter.line_segment(
        [center, needle_end],
        Stroke::new(3.0, Color32::from_rgb(230, 220, 90)),
    );
    painter.circle_filled(center, r * 0.08, Color32::from_rgb(50, 90, 220));

    painter.text(
        Pos2::new(center.x, center.y + r * 0.34),
        egui::Align2::CENTER_CENTER,
        unit,
        egui::FontId::proportional(r * 0.13),
        Color32::from_gray(180),
    );
    painter.text(
        Pos2::new(center.x, center.y + r * 0.54),
        egui::Align2::CENTER_CENTER,
        format!("{:.*}", decimals, v),
        egui::FontId::proportional(r * 0.15),
        color,
    );
    painter.text(
        Pos2::new(center.x, center.y - r * 0.35),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(r * 0.12),
        Color32::from_gray(200),
    );
}

fn draw_dpad(painter: &egui::Painter, rect: Rect, live: &LiveValue, color: Color32) {
    let center = rect.center();
    let arm = rect.width() / 2.0 * 0.7;
    let size = rect.width() / 6.0;

    let pressed = match live {
        LiveValue::Dpad { pressed } => pressed.as_deref(),
        _ => None,
    };

    for (dir, dx, dy) in [
        ("UP", 0.0, -1.0),
        ("DOWN", 0.0, 1.0),
        ("LEFT", -1.0, 0.0),
        ("RIGHT", 1.0, 0.0),
    ] {
        let p = Pos2::new(center.x + dx * arm, center.y + dy * arm);
        let c = if pressed == Some(dir) {
            Color32::from_rgb(100, 200, 100)
        } else {
            color
        };
        painter.circle_filled(p, size * 0.5, c);
    }
    painter.circle_filled(center, size * 0.4, color);
}

fn draw_steering_wheel(painter: &egui::Painter, rect: Rect, live: &LiveValue, color: Color32) {
    let center = rect.center();
    let r = rect.width().min(rect.height()) / 2.0;
    painter.circle_stroke(center, r, Stroke::new(3.0, color));

    let a = match live {
        LiveValue::SteeringWheel { angle } => *angle,
        _ => 0.0,
    };
    let rad = a.to_radians();
    let end = Pos2::new(center.x + rad.sin() * r * 0.9, center.y - rad.cos() * r * 0.9);
    painter.line_segment(
        [center, end],
        Stroke::new(3.0, Color32::from_rgb(200, 100, 100)),
    );
}

fn draw_led(painter: &egui::Painter, rect: Rect, color: Color32) {
    let center = rect.center();
    let r = rect.width().min(rect.height()) / 2.0;
    painter.circle_filled(center, r, Color32::from_rgb(60, 60, 60));
    painter.circle_stroke(center, r, Stroke::new(2.0, color));
}

fn format_live(live: Option<&LiveValue>) -> String {
    match live {
        Some(LiveValue::Joystick { x, y }) => format!("x={:.2}, y={:.2}", x, y),
        Some(LiveValue::Button { state }) => format!("Durum: {}", state),
        Some(LiveValue::Switch { state }) => {
            format!("Durum: {}", if *state { "AÇIK" } else { "KAPALI" })
        }
        Some(LiveValue::Slider { value }) => format!("Değer: {:.2}", value),
        Some(LiveValue::Gauge { value }) => format!("Değer: {:.1}", value),
        Some(LiveValue::SteeringWheel { angle }) => format!("Açı: {:.1}°", angle),
        Some(LiveValue::Dpad { pressed }) => match pressed {
            Some(d) => format!("Yön: {}", d),
            None => "Yön: -".to_string(),
        },
        Some(LiveValue::Gyro { x, y, z }) => format!("Gyro: {:.3}, {:.3}, {:.3}", x, y, z),
        Some(LiveValue::Accel { x, y, z }) => format!("Accel: {:.3}, {:.3}, {:.3}", x, y, z),
        Some(LiveValue::Mag { x, y, z }) => format!("Mag: {:.3}, {:.3}, {:.3}", x, y, z),
        _ => "Değer: -".to_string(),
    }
}

fn mapping_options_for_type(item_type: &str) -> Vec<(&'static str, Mapping)> {
    match item_type {
        "JOYSTICK" => vec![
            ("Eşleme yok", Mapping::None),
            (
                "Sol Kol (X/Y)",
                Mapping::AxisPair {
                    x: "ABS_X".into(),
                    y: "ABS_Y".into(),
                },
            ),
            (
                "Sağ Kol (X/Y)",
                Mapping::AxisPair {
                    x: "ABS_RX".into(),
                    y: "ABS_RY".into(),
                },
            ),
        ],
        "BUTTON" | "SWITCH" => vec![
            ("Eşleme yok", Mapping::None),
            (
                "A",
                Mapping::Button {
                    code: "BTN_SOUTH".into(),
                },
            ),
            (
                "B",
                Mapping::Button {
                    code: "BTN_EAST".into(),
                },
            ),
            (
                "X",
                Mapping::Button {
                    code: "BTN_WEST".into(),
                },
            ),
            (
                "Y",
                Mapping::Button {
                    code: "BTN_NORTH".into(),
                },
            ),
            (
                "LB",
                Mapping::Button {
                    code: "BTN_TL".into(),
                },
            ),
            (
                "RB",
                Mapping::Button {
                    code: "BTN_TR".into(),
                },
            ),
            (
                "Back",
                Mapping::Button {
                    code: "BTN_SELECT".into(),
                },
            ),
            (
                "Start",
                Mapping::Button {
                    code: "BTN_START".into(),
                },
            ),
            (
                "Guide",
                Mapping::Button {
                    code: "BTN_MODE".into(),
                },
            ),
            (
                "L3",
                Mapping::Button {
                    code: "BTN_THUMBL".into(),
                },
            ),
            (
                "R3",
                Mapping::Button {
                    code: "BTN_THUMBR".into(),
                },
            ),
        ],
        "SLIDER" | "STEP_SLIDER" | "GAUGE" => vec![
            ("Eşleme yok", Mapping::None),
            (
                "Sol Tetik (Z)",
                Mapping::Axis {
                    code: "ABS_Z".into(),
                },
            ),
            (
                "Sağ Tetik (RZ)",
                Mapping::Axis {
                    code: "ABS_RZ".into(),
                },
            ),
            (
                "Sol Kol X",
                Mapping::Axis {
                    code: "ABS_X".into(),
                },
            ),
            (
                "Sol Kol Y",
                Mapping::Axis {
                    code: "ABS_Y".into(),
                },
            ),
            (
                "Sağ Kol X",
                Mapping::Axis {
                    code: "ABS_RX".into(),
                },
            ),
            (
                "Sağ Kol Y",
                Mapping::Axis {
                    code: "ABS_RY".into(),
                },
            ),
            (
                "Sol Kol X (Bipolar)",
                Mapping::BipolarAxis {
                    code: "ABS_X".into(),
                },
            ),
            (
                "Sol Kol Y (Bipolar)",
                Mapping::BipolarAxis {
                    code: "ABS_Y".into(),
                },
            ),
            (
                "Sağ Kol X (Bipolar)",
                Mapping::BipolarAxis {
                    code: "ABS_RX".into(),
                },
            ),
            (
                "Sağ Kol Y (Bipolar)",
                Mapping::BipolarAxis {
                    code: "ABS_RY".into(),
                },
            ),
            (
                "Sol Tetik (Z) Bipolar",
                Mapping::BipolarAxis {
                    code: "ABS_Z".into(),
                },
            ),
            (
                "Sağ Tetik (RZ) Bipolar",
                Mapping::BipolarAxis {
                    code: "ABS_RZ".into(),
                },
            ),
        ],
        "STEERING_WHEEL" => vec![
            ("Eşleme yok", Mapping::None),
            (
                "Sağ Kol X",
                Mapping::Axis {
                    code: "ABS_RX".into(),
                },
            ),
            (
                "Sol Kol X",
                Mapping::Axis {
                    code: "ABS_X".into(),
                },
            ),
        ],
        "DPAD" => vec![
            ("Eşleme yok", Mapping::None),
            (
                "D-Pad",
                Mapping::Hat {
                    x: "ABS_HAT0X".into(),
                    y: "ABS_HAT0Y".into(),
                },
            ),
        ],
        _ => vec![("Eşleme yok", Mapping::None)],
    }
}

fn mapping_to_label(m: &Mapping) -> String {
    match m {
        Mapping::None => "Eşleme yok".to_string(),
        Mapping::Button { code } => format!("Buton: {}", friendly_button(code)),
        Mapping::Axis { code } => format!("Eksen: {}", friendly_axis(code)),
        Mapping::BipolarAxis { code } => format!("Bipolar: {}", friendly_axis(code)),
        Mapping::AxisPair { x, y } => format!("Kol: {} / {}", friendly_axis(x), friendly_axis(y)),
        Mapping::Hat { .. } => "D-Pad".to_string(),
        Mapping::Orientation { .. } => "Yönelim (özel panel)".to_string(),
    }
}

fn friendly_axis(code: &str) -> &str {
    match code {
        "ABS_X" => "Sol X",
        "ABS_Y" => "Sol Y",
        "ABS_RX" => "Sağ X",
        "ABS_RY" => "Sağ Y",
        "ABS_Z" => "Sol Tetik",
        "ABS_RZ" => "Sağ Tetik",
        "ABS_HAT0X" => "D-Pad X",
        "ABS_HAT0Y" => "D-Pad Y",
        _ => code,
    }
}

fn friendly_button(code: &str) -> &str {
    match code {
        "BTN_SOUTH" => "A",
        "BTN_EAST" => "B",
        "BTN_NORTH" => "Y",
        "BTN_WEST" => "X",
        "BTN_TL" => "LB",
        "BTN_TR" => "RB",
        "BTN_SELECT" => "Back",
        "BTN_START" => "Start",
        "BTN_MODE" => "Guide",
        "BTN_THUMBL" => "L3",
        "BTN_THUMBR" => "R3",
        _ => code,
    }
}
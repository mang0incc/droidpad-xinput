mod gamepad;
mod layout;
mod protocol;
mod state;
mod ui;

use anyhow::Result;
use futures_util::{SinkExt, StreamExt};
use protocol::DroidPadMessage;
use state::{quat_conj, quat_mul, quat_to_euler, AppState, Mapping};
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use tokio::net::TcpListener;
use tokio_tungstenite::tungstenite::Message;
use tracing::{error, info, warn};
use ui::DroidPadApp;

pub struct Shared {
    pub state: Mutex<AppState>,
    pub gamepad: Mutex<gamepad::VirtualGamepad>,
    pub ws_tx: tokio::sync::broadcast::Sender<String>,
}

fn main() -> Result<()> {
    tracing_subscriber::fmt::init();

    let config_dir = directories::ProjectDirs::from("com", "mang0", "droidpad-xinput")
        .map(|d| d.config_dir().to_path_buf())
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    let config_path = config_dir.join("mappings.json");

    let mut app_state = AppState::new(config_path);
    app_state.load_mappings();
    let gamepad = gamepad::VirtualGamepad::new()?;
    app_state.xinput_ok = true;

    let (ws_tx, _) = tokio::sync::broadcast::channel(16);

    let shared = Arc::new(Shared {
        state: Mutex::new(app_state),
        gamepad: Mutex::new(gamepad),
        ws_tx,
    });

    let shared_ws = shared.clone();
    std::thread::spawn(move || {
        let rt = tokio::runtime::Runtime::new().expect("Tokio runtime oluşturulamadı");
        rt.block_on(async move {
            if let Err(e) = run_ws_server(shared_ws).await {
                error!("WS sunucu hatası: {}", e);
            }
        });
    });

    let native_options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 800.0])
            .with_title("DroidPad XInput"),
        ..Default::default()
    };

    eframe::run_native(
        "DroidPad XInput",
        native_options,
        Box::new(move |_cc| Ok(Box::new(DroidPadApp::new(shared)))),
    )
    .map_err(|e| anyhow::anyhow!("UI başlatılamadı: {}", e))?;

    Ok(())
}

async fn run_ws_server(shared: Arc<Shared>) -> Result<()> {
    let addr = SocketAddr::from(([0, 0, 0, 0], 1715));
    let listener = TcpListener::bind(addr).await?;
    info!("WebSocket sunucusu dinleniyor: {}", addr);

    loop {
        let (stream, peer) = listener.accept().await?;
        info!("Yeni bağlantı: {}", peer);
        let shared = shared.clone();
        tokio::spawn(async move {
            if let Err(e) = handle_connection(stream, peer, shared).await {
                error!("Bağlantı hatası ({}): {}", peer, e);
            }
        });
    }
}

async fn handle_connection(
    stream: tokio::net::TcpStream,
    peer: SocketAddr,
    shared: Arc<Shared>,
) -> Result<()> {
    let ws_stream = tokio_tungstenite::accept_async(stream).await?;
    info!("WebSocket el sıkışması: {}", peer);

    shared.state.lock().unwrap().connected_peers.push(peer);

    let (mut write, mut read) = ws_stream.split();
    let mut ws_rx = shared.ws_tx.subscribe();

    loop {
        tokio::select! {
            msg_opt = read.next() => {
                let msg = match msg_opt {
                    Some(Ok(m)) => m,
                    Some(Err(e)) => {
                        warn!("WS okuma hatası ({}): {}", peer, e);
                        break;
                    }
                    None => break,
                };

                match msg {
                    Message::Text(text) => {
                        match serde_json::from_str::<DroidPadMessage>(&text) {
                            Ok(parsed) => {
                                let mut st = shared.state.lock().unwrap();
                                st.update_live(&parsed);

                                if parsed.is_logged() {
                                    st.push_message(text.clone());
                                }
                                if parsed.is_sensor() {
                                    tracing::debug!("Sensör: {:?}", parsed);
                                }
                                if let DroidPadMessage::LAYOUT { layout } = &parsed {
                                    match serde_json::from_value::<layout::ControlPadLayout>(layout.clone()) {
                                        Ok(parsed_layout) => {
                                            st.layout = Some(parsed_layout);
                                            st.highlighted = None;
                                            info!("Layout telefondan alındı");
                                        }
                                        Err(e) => warn!("LAYOUT parse hatası: {}", e),
                                    }
                                }
                                if parsed.needs_dispatch() {
                                    let mut gp = shared.gamepad.lock().unwrap();
                                    dispatch(&parsed, &st, &mut gp);
                                }
                            }
                            Err(e) => {
                                warn!("JSON ayrıştırma hatası: {}. Ham: {}", e, text);
                            }
                        }
                    }
                    Message::Ping(payload) => {
                        let _ = write.send(Message::Pong(payload)).await;
                    }
                    Message::Close(_) => break,
                    _ => {}
                }
            }
            cmd_res = ws_rx.recv() => {
                match cmd_res {
                    Ok(cmd) => {
                        let _ = write.send(Message::Text(cmd.into())).await;
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
            }
        }
    }

    shared.state.lock().unwrap().connected_peers.retain(|p| *p != peer);
    info!("Bağlantı kapandı: {}", peer);
    Ok(())
}

fn dispatch(msg: &DroidPadMessage, state: &AppState, gp: &mut gamepad::VirtualGamepad) {
    match msg {
        DroidPadMessage::JOYSTICK { id, x, y } => {
            if let Mapping::AxisPair { x: ax, y: ay } = state.get_mapping(id) {
                let _ = gp.emit_axis_code(&ax, scale_axis(*x));
                let _ = gp.emit_axis_code(&ay, scale_axis(*y));
            }
        }
        DroidPadMessage::BUTTON { id, state: bs } => {
            if let Mapping::Button { code } = state.get_mapping(id) {
                match bs {
                    protocol::ButtonState::PRESS => { let _ = gp.emit_button_code(&code, true); }
                    protocol::ButtonState::RELEASE => { let _ = gp.emit_button_code(&code, false); }
                    protocol::ButtonState::CLICK => {
                        let _ = gp.emit_button_code(&code, true);
                        let _ = gp.emit_button_code(&code, false);
                    }
                }
            }
        }
        DroidPadMessage::SWITCH { id, state: s } => {
            if let Mapping::Button { code } = state.get_mapping(id) {
                let _ = gp.emit_button_code(&code, *s);
            }
        }
        DroidPadMessage::SLIDER { id, value } => {
            match state.get_mapping(id) {
                Mapping::Axis { code } => {
                    let normalized = normalize_slider(*value, state.find_item(id));
                    let raw = (normalized * 32767.0).round() as i32;
                    let _ = gp.emit_axis_code(&code, raw);
                }
                Mapping::BipolarAxis { code } => {
                    let normalized = normalize_slider(*value, state.find_item(id));
                    let raw = ((normalized * 2.0 - 1.0) * 32767.0).round() as i32;
                    let _ = gp.emit_axis_code(&code, raw);
                }
                _ => {}
            }
        }
        DroidPadMessage::GAUGE { id, value } => {
            match state.get_mapping(id) {
                Mapping::Axis { code } => {
                    let normalized =
                        (*value / crate::layout::DEFAULT_GAUGE_MAX).clamp(0.0, 1.0);
                    let raw = (normalized * 32767.0).round() as i32;
                    let _ = gp.emit_axis_code(&code, raw);
                }
                Mapping::BipolarAxis { code } => {
                    let normalized =
                        (*value / crate::layout::DEFAULT_GAUGE_MAX).clamp(0.0, 1.0);
                    let raw = ((normalized * 2.0 - 1.0) * 32767.0).round() as i32;
                    let _ = gp.emit_axis_code(&code, raw);
                }
                _ => {}
            }
        }
        DroidPadMessage::DPAD { id, button, state: ds } => {
            if let Mapping::Hat { x, y } = state.get_mapping(id) {
                let pressed = matches!(ds, protocol::DpadState::PRESS | protocol::DpadState::CLICK);
                let (code, val) = match button {
                    protocol::DpadButton::LEFT  => (x, if pressed { -1 } else { 0 }),
                    protocol::DpadButton::RIGHT => (x, if pressed { 1 } else { 0 }),
                    protocol::DpadButton::UP    => (y, if pressed { -1 } else { 0 }),
                    protocol::DpadButton::DOWN  => (y, if pressed { 1 } else { 0 }),
                };
                let _ = gp.emit_axis_code(&code, val);
            }
        }
        DroidPadMessage::STEERING_WHEEL { id, angle } => {
            if let Mapping::Axis { code } = state.get_mapping(id) {
                let normalized = (*angle / 180.0).clamp(-1.0, 1.0);
                let _ = gp.emit_axis_code(&code, scale_axis(normalized));
            }
        }
        DroidPadMessage::ROTATION_VECTOR { x, y, z, w } => {
            let neutral = state.neutral_quat;
            let relative = quat_mul(quat_conj(neutral), (*x, *y, *z, *w));
            let (azimuth, pitch, roll) =
                quat_to_euler(relative.0, relative.1, relative.2, relative.3);

            if let Mapping::Orientation {
                pitch_axis,
                roll_axis,
                yaw_axis,
                sensitivity,
                deadzone,
                invert_pitch,
                invert_roll,
                invert_yaw,
            } = state.get_mapping("@ORIENTATION")
            {
                let emit = |val: f32, axis: &str, invert: bool, gp: &mut gamepad::VirtualGamepad| {
                    if axis.is_empty() {
                        return;
                    }
                    let v = if val.abs() < deadzone { 0.0 } else { val };
                    let v = if invert { -v } else { v };
                    let n = (v * sensitivity).clamp(-1.0, 1.0);
                    let _ = gp.emit_axis_code(axis, (n * 32767.0).round() as i32);
                };
                emit(pitch, &pitch_axis, invert_pitch, gp);
                emit(roll, &roll_axis, invert_roll, gp);
                emit(azimuth, &yaw_axis, invert_yaw, gp);
            }
        }
        DroidPadMessage::LOG { message } => info!("DroidPad LOG: {}", message),
        _ => {}
    }
}

fn scale_axis(v: f32) -> i32 {
    (v.clamp(-1.0, 1.0) * 32767.0).round() as i32
}

fn normalize_slider(value: f32, item: Option<&layout::ControlPadItem>) -> f32 {
    if let Some(it) = item {
        if it.item_type == "STEP_SLIDER" {
            let steps = it.parsed_properties().steps.unwrap_or(20).max(1) as f32;
            return (value / steps).clamp(0.0, 1.0);
        }
    }
    (value / layout::DEFAULT_SLIDER_MAX).clamp(0.0, 1.0)
}
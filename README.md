# DroidPad XInput

DroidPad Android uygulamasından gelen JSON mesajlarını Linux'ta sanal Xbox 360 koluna dönüştüren istemci.

## Özellikler
- WebSocket üzerinden DroidPad bağlantısı (port 1715)
- `uinput` ile sanal Xbox 360 kolu
- Layout JSON yükleme ve görsel canvas
- Widget bazlı eşleme (buton, unipolar/bipolar eksen, D-pad, joystick)
- Eşlemeleri `~/.config/droidpad-xinput/mappings.json`'a kaydetme

## Gereksinimler
- Rust
- `libevdev`, `dbus`, `BlueZ` (Bluetooth için)
- `libayatana-appindicator`, `gtk3`, `vulkan-loader`, `wayland`/`libX11`, `libxkbcommon`, `fontconfig`/`freetype`, `openssl`, `alsa-lib`, `xdotool`, `curl`, `glib`, `gdk-pixbuf`, `atk`, `pango`, `libGL`

## `/dev/uinput` İzinleri
```bash
echo 'KERNEL=="uinput", MODE="0660", GROUP="input", OPTIONS+="static_node=uinput"' | sudo tee /etc/udev/rules.d/99-uinput.rules
sudo udevadm control --reload-rules && sudo udevadm trigger
sudo usermod -aG input $USER

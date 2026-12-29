# DroidPad XInput

DroidPad Android uygulamasından gelen JSON mesajlarını Linux'ta sanal Xbox 360 koluna dönüştüren ve ağırlıklı olarak FlightGear uçuş simülatörü ile kokpit telemetri köprüsü kurmak için tasarlanmış istemci.

## Özellikler

- WebSocket üzerinden DroidPad bağlantısı (varsayılan port 1715)
- `uinput` ile sanal Xbox 360 kolu (045e:028e)
- Layout JSON yükleme, rotasyon desteği ile görsel canvas çizimi ve canlı widget geri bildirimi
- Widget bazlı eşleme (buton, unipolar/bipolar eksen, D-Pad, joystick)
- FlightGear HTTP telemetri köprüsü (varsayılan `http://localhost:18080`)
- `GAUGE` widget'ları için FlightGear property yolları, çarpan, min/max, etiket ve birim ayarları
- Telefon göstergelerini 0-100 aralığına normalize ederek DroidPad'e gönderme
- Eşlemeleri `~/.config/droidpad-xinput/mappings.json` dosyasına kalıcı kaydetme
- Sensör mesajlarını (gyro, accel, mag) JSON logundan ayıklayıp canlı durumda gösterme

## Gereksinimler

- Rust
- `libevdev`, `dbus`, `BlueZ` (Bluetooth için)
- `libayatana-appindicator`, `gtk3`, `vulkan-loader`, `wayland`/`libX11`, `libxkbcommon`, `fontconfig`/`freetype`, `openssl`, `alsa-lib`, `xdotool`, `curl`, `glib`, `gdk-pixbuf`, `atk`, `pango`, `libGL`

## `/dev/uinput` İzinleri

```bash
echo 'KERNEL=="uinput", MODE="0660", GROUP="input", OPTIONS+="static_node=uinput"' | sudo tee /etc/udev/rules.d/99-uinput.rules
sudo udevadm control --reload-rules && sudo udevadm trigger
sudo usermod -aG input $USER
```

Ardından oturumu kapatıp yeniden açın.

## Çalıştırma

```bash
cargo run
```

## FlightGear Kullanımı

1. DroidPad uygulamasında WebSocket bağlantısını bilgisayarın IP adresi ve 1715 portuna ayarlayın.
2. Layout JSON dosyasını uygulamada **Layout Aç** butonuyla yükleyin.
3. FlightGear'ı HTTP telemetri sunucusu 18080 portunda çalışacak şekilde başlatın.
4. Arayüzde FlightGear telemetrisini etkinleştirin ve gauge widget'larını IAS, VS gibi property'lere bağlayın.
5. Kontrol eksenlerini (aileron, elevator, rudder, throttle) slider, joystick veya D-Pad widget'larından ilgili Xbox 360 eksenlerine eşleyin.

## .deb Paketi

```bash
cargo install cargo-deb
cargo deb
sudo dpkg -i target/debian/droidpad-xinput_*.deb
```

## Lisans

MIT

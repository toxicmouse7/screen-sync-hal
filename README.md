# Screen Sync HAL

ESP32 firmware for the [Screen Sync desktop app](https://gitlab.toxicmouse7.ru/toxicmouse7/screen-sync). It receives RGB frames over Wi-Fi and drives a WS2812B LED strip for screen-synced ambient lighting.

## Features

- Joins a WPA2-Personal Wi-Fi network, obtains an IPv4 address through DHCP, and advertises `screen-sync.local` via mDNS.
- Receives RGB frames as UDP datagrams on port `5000`. Each datagram must contain exactly three bytes per configured LED, in RGB order.
- Drives the WS2812B strip via RMT on the ESP32's second core. Smooths color transitions and turns the strip off after five seconds without a valid frame.

## Build and flash

Install Rust with `rustup`, then install [espup](https://github.com/esp-rs/espup) and [espflash](https://github.com/esp-rs/espflash). Run the following from the repository root on Linux or WSL:

```bash
espup install
source ~/export-esp.sh
read -r -p 'Wi-Fi SSID: ' SSID
read -r -s -p 'Wi-Fi password: ' PASSWORD
printf '\n'
export SSID PASSWORD
cargo build --release --locked
```

For a distributed firmware build, use the source revision that matches that build. The project selects the `esp` Rust toolchain and the `xtensa-esp32-none-elf` target automatically. Wi-Fi credentials are compiled into the firmware image.

Connect the strip's data input to GPIO32 and share ground between the ESP32 and the LED power supply. The default strip length is 124 LEDs. For a different length, change `LED_COUNT` in [`src/main.rs`](src/main.rs) before building and use the same total in the desktop app's strip layout.

Connect the ESP32 over USB and run `cargo run --release --locked` in the same shell to flash it and open the serial monitor. The ESP32 serial port must be available to the shell, including when using WSL.

Once the ESP32 and your PC are on the same local network, add the controller in Screen Sync using automatic discovery or its IPv4 address.

## Roadmap

- Add support for ESP32-C3.
- Add runtime LED configuration

## License

The project's original code is licensed under [LGPL-3.0-only](LICENSE). The full terms are in [COPYING.LESSER](COPYING.LESSER) and [COPYING](COPYING). Portions from the `esp-generate` template are used under the [MIT license](LICENSE-MIT).

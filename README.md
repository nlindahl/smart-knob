# SmartKnob Zephyr + Studio

Zephyr firmware for the **Seedlabs SmartKnob Dev Kit v0.1**, with an LVGL UI and a **Rust/WASM browser view editor**. The first release includes motor feedback, press sensing, the 240×240 display, USB view upload, persistent views/calibration, and the 72-LED ring.

The firmware cross-compiles for ESP32-S3. The editor, shared renderer, model, and serial protocol have automated tests. **Physical hardware operation has not been validated in this workspace.** Follow [hardware bring-up](docs/hardware.md) before treating this as a replacement for the factory firmware.

[View editor screenshots and SmartKnob display previews](docs/screenshots/README.md).

## Hosted editor

The GitHub Pages deployment target is **https://nlindahl.github.io/smart-knob/**.
The `Deploy editor to Pages` workflow builds both WASM modules, checks them under the
`/smart-knob/` URL prefix, and deploys the static site on pushes to `main` or manual runs.
GitHub Pages must be enabled with **GitHub Actions** as the source in
[Settings → Pages](https://github.com/nlindahl/smart-knob/settings/pages).
The hosted editor supports USB in desktop Chrome/Edge over HTTPS. Project data stays
in browser local storage; export JSON to transfer projects between the hosted site
and localhost, which use separate browser storage origins.

### Install firmware from your browser

Open the hosted [firmware installer](https://nlindahl.github.io/smart-knob/install.html),
or click **Install firmware** on the editor's **Device** tab. Use desktop Chrome/Edge
and a USB data cable. The installer shows the exact source revision and verifies
the firmware's SHA-256 before enabling installation. The editor releases its USB
port before navigating to the installer; close other editor tabs and serial monitors.

Normal updates preserve this project's saved views and calibration. Leave **Erase
device** unchecked to preserve them; selecting it erases the entire flash. Factory
settings use a different format. The installer includes full-flash backup/restore
commands, BOOT/EN-RST recovery instructions, downloads, and a command-line fallback.
Browser backup is not supported by ESP Web Tools. Physical flashing and operation
remain untested; follow [hardware bring-up](docs/hardware.md) before enabling motor
feedback. Firmware artifact details are in [firmware-packaging.md](docs/firmware-packaging.md).

## Use the prebuilt editor

The delivery archive includes `web/pkg`, `web/preview.js`, and `web/preview.wasm`. From the extracted project:

```sh
python3 scripts/serve.py
```

Open **http://localhost:8080**. The editor is laid out like a design tool:

- **Toolbar**: the project menu (new, import/export JSON, export bundle, export LVGL C code), drawing tools in the centre, history, undo/redo, **▶ Simulate**, the device status chip, and the zoom level.
- **Layers** (left): each screen (view) with its widgets listed front-most first. Click to select; right-click for start screen, duplicate, reorder, copy, and delete.
- **Assets** (left): ready-made components (gauge, big value, title, progress bar, status dot, card) and your own, saved from the selected widget or a whole screen and kept in the browser for every project; the project's colors and saved swatches, which apply to the selected widget or the screen background; and the three built-in font sizes with how many text widgets use each.
- **Canvas** (centre): the 240 × 240 display at up to 1200% with rulers, the LVGL render, selection handles, and pink smart guides that snap to the display's edges and centre and to other widgets. A pixel grid appears from 600%.
- **Inspector** (right): **Design** (size, position, alignment, color, text, stacking), **Events** (what short and long presses open), **Knob** (motor feedback and LED ring), and **Device** (USB).

The **Knob** tab plots the torque the knob will produce while turning, computed by the firmware's own haptics code, so the effect of strength, snap, click and end stops is visible before you feel it. **▶ Simulate** replaces the canvas with the knob: drag around the bezel or scroll to turn, click the display to press, and right-click for a long press. Projects are saved in browser local storage; export JSON for a portable backup.

The **History** button (clock) opens the session's actions, each labelled ("Moved Value 3", "Changed motor feedback on “Bounded”"); click one to return to the project as it was right after it. Quick repeats such as a slider drag count as one action. Named **checkpoints** are saved in the browser alongside the project and survive reloads; restoring one is itself undoable.

**Export LVGL C code** writes `smartknob_ui.c`: standalone LVGL 9 source that builds every screen with the same calls and styles as the firmware renderer, plus `ui_init()`, `ui_set_value(position, progress)` for the value, arc and bar widgets, and `ui_press(long_press)` for the screen events. It needs Montserrat 16/24/32 enabled in `lv_conf.h`. The SmartKnob firmware itself loads the bundle, not this code.

| Shortcut | Action |
|---|---|
| V / H | Select / pan tool (or hold Space, or drag with the middle button) |
| T, N, A, B, R, O | Place a label, value, arc, bar, rectangle, or circle; Shift-click keeps the tool |
| Ctrl/Cmd+Z, Ctrl/Cmd+Shift+Z or Ctrl/Cmd+Y | Undo, redo |
| Arrows, Shift+arrows | Nudge the selected widget by 1 or 10 px |
| Ctrl/Cmd+C, V, D | Copy, paste, duplicate |
| Ctrl/Cmd+], Ctrl/Cmd+[ | Bring forward, send backward |
| Delete or Backspace, Esc | Delete the widget, clear the selection |
| Ctrl/Cmd+wheel, + / −, 0 | Zoom at the pointer, zoom, zoom to fit; the wheel pans |
| Alt while dragging | Move or resize without snapping |
| P | Toggle the simulator; in it, arrows turn by a detent, Enter presses, Shift+Enter long-presses |

The preview runs **the same C LVGL renderer and haptic/LED algorithms as firmware**, compiled with Emscripten. Its simulation shows positions and requested voltage; physical feedback is tested on a connected knob. Firmware renders RGB565; the browser renders XRGB8888, so color quantization differs slightly.

Use **Connect USB** in a browser with Web Serial (desktop Chrome/Edge, or Firefox where enabled) on localhost or HTTPS. **Live sync** is on by default: about 250 ms after an edit settles, the project is sent to the knob's RAM, and picking a view in the editor shows it on the knob. In the other direction, turning the knob drives the preview's position and motor readout at 10 Hz, and pressing it to change view switches the editor too. On connect, the editor's project replaces what is running (RAM only; a reboot restores the saved project). **Save to device** persists it through reboot. With live sync off, **Test views** and **Show selected view** do the same manually. These controls are on the **Device** tab, which also calibrates, tares, stops, and enables the motor. Other browsers can edit and export files; use `knobctl` for USB when Web Serial is unavailable.

## Included behavior

- Free rotation, fine/coarse detents, bounded rotation with end stops, magnetic detents at selected positions, and a two-position switch.
- Adjustable spacing, detent/end-stop strength, snap threshold, damping, and initial position per view.
- Short/long press navigation and press/release haptic pulses.
- LED off, solid, position, progress, and rainbow modes; color, accent, brightness, rotation offset, direction, and press/view-change flashes per view.
- Label, numeric value with suffix, arc, bar, rectangle, and circle widgets. Numeric/arc/bar widgets bind to the active knob value.
- Up to 8 views, 16 widgets per view, and 16 magnetic detent positions. Built-in fonts are 16/24/32 px Montserrat; text is printable ASCII in v1.

The LED renderer applies a conservative estimated 180 mA ring budget. High brightness and full-white patterns scale down automatically. Wi-Fi, MQTT/Home Assistant, Spotify, OTA, ambient-light and proximity behavior are planned after this core release.

## Pinned versions

Pinned versions. Zephyr, LVGL and the Zephyr SDK were checked against their upstream release tags on **2026-11-26** (Zephyr 4.5.0, LVGL 9.6.0 and SDK 1.0.1 are the latest stable releases); the other tools were last checked on 2026-10-14.

| Dependency/tool | Version |
|---|---|
| Zephyr | 4.5.0 |
| LVGL | 9.6.0 (Zephyr module `c9ffd46`) |
| Rust | 1.99.0 |
| egui / eframe | 0.36.2 |
| Zephyr SDK | 1.0.1 |
| Emscripten | 6.0.12 |
| wasm-bindgen / CLI | 0.2.129 |
| west | 1.5.0 |
| CMake | 4.4.4 |
| Ninja | 1.13.2 |
| esptool | 5.5.0 |
| clang-format | 23.1.3 |
| Playwright | 1.64.0 |

`Cargo.lock`, `rust-toolchain.toml`, `requirements-dev.txt`, and `west.yml` pin dependencies. [west-lock.yml](docs/west-lock.yml) records exact source commits. Espressif HAL follows Zephyr's supported revision. LVGL is Zephyr's own 9.6.0-based module, pinned by Zephyr's manifest and configured through Kconfig in `firmware/prj.conf`. Host tests and the browser preview build the same commit, fetched by `scripts/fetch-lvgl.sh`; the firmware workflow fails if the two diverge.

## Build firmware

Use a west workspace with this repository named `smart-knob`:

```sh
python3 -m venv .venv
. .venv/bin/activate
pip install -r smart-knob/requirements-dev.txt
west init -l smart-knob
west update --narrow -o=--depth=1
pip install -r zephyr/scripts/requirements-base.txt
west blobs fetch hal_espressif
west sdk install --version 1.0.1 --gnu-toolchains xtensa-espressif_esp32s3_zephyr-elf
west build -b esp32s3_devkitc/esp32s3/procpu smart-knob/firmware -d smart-knob/build-firmware
```

On Linux, install the [Zephyr host prerequisites](https://docs.zephyrproject.org/latest/develop/getting_started/index.html), including a device-tree compiler. If the SDK is installed elsewhere, set `ZEPHYR_SDK_INSTALL_DIR`. The board overlay configures 16 MB flash; PSRAM is not required by this release.

The image is `build-firmware/zephyr/zephyr.bin`. To flash your connected device after completing bring-up checks:

```sh
west flash -d smart-knob/build-firmware --esp-device /dev/ttyACM0
```

The delivery archive also includes `artifacts/firmware.bin` for the same board. It uses ESP32 simple boot at address `0x0`:

```sh
esptool --chip esp32s3 --port /dev/ttyACM0 write-flash 0x0 artifacts/firmware.bin
```

Close the browser USB connection before flashing. This firmware uses its own NVS calibration format; recalibrate after replacing the factory firmware.

## Rust CLI

Install Rust using rustup; the repository toolchain file selects 1.99.0.

```sh
cargo run --locked -p knobctl -- ports
cargo run --locked -p knobctl -- validate examples/demo.json
cargo run --locked -p knobctl -- compile examples/demo.json demo.skv
cargo run --locked -p knobctl -- upload demo.skv --port /dev/ttyACM0 --save
cargo run --locked -p knobctl -- state --port /dev/ttyACM0
cargo run --locked -p knobctl -- calibrate --port /dev/ttyACM0
cargo run --locked -p knobctl -- select 4 --port /dev/ttyACM0
cargo run --locked -p knobctl -- diag --port /dev/ttyACM0      # encoder + calibration details
cargo run --locked -p knobctl -- watch --port /dev/ttyACM0     # print state changes while turning
```

Additional commands: `demo OUTPUT`, `tare`, `stop`, `enable`, and `save`. Serial commands use the new protocol described in [protocol.md](docs/protocol.md); the factory Python/web clients use a different protocol.

## Build the browser editor

Activate Emscripten 6.0.12 in your shell, then:

```sh
cargo install wasm-bindgen-cli --version 0.2.129 --locked
scripts/build-web.sh
python3 scripts/serve.py
```

`LVGL_DIR` can point at a separate checkout made with `scripts/fetch-lvgl.sh DIR`. Otherwise the script uses the west module. The editor's UI/model are Rust; `web/bridge.js` handles browser file dialogs, Web Serial, and the LVGL WASM module.

## Verify

```sh
scripts/check.sh
# With the editor served on localhost:8080:
npm ci --prefix tests
node tests/browser.mjs
```

Set `CHROMIUM_PATH` if Chromium is not at `/usr/bin/chromium`. On machines without an installed browser, install Chromium through Playwright and adjust the executable path. In ptrace-based sandboxes LeakSanitizer cannot enumerate threads; use `ASAN_OPTIONS=detect_leaks=0` there. Address and undefined-behavior checks remain active.

Tests cover bounds, fast detent transitions, angle wraparound, magnetic mode, voltage limits, PWM comparator spacing, encoder CRC, LED budget/direction/flashes, model validation, truncated/mutated bundles, Rust-to-C serial uploads, rejection preserving active views, actual LVGL rendering, and browser editing/undo/redo/persistence.

## Layout and attribution

`core/` contains portable C behavior, bundle decoding, serial protocol, and LVGL rendering. `firmware/` contains Zephyr hardware adapters. `crates/view-model` defines editable JSON and bundle compilation; `crates/editor` is the browser app; `crates/knobctl` is the CLI. `examples/demo.json` provides the six feedback presets.

Based on the hardware and behavior of [Seedlabs' firmware](https://github.com/SeedLabs-it/smartknob-firmware), inspected at commit `afd6632dca517cb9b8a20c761e033d8f3181c47e`, and the original [Scott Bez SmartKnob](https://github.com/scottbez1/smartknob). The upstream [license](LICENSE.md) is retained. Dependencies retain their own licenses; see [THIRD_PARTY.md](THIRD_PARTY.md).

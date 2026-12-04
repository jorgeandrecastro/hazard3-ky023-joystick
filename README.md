[![crates.io](https://img.shields.io/crates/v/hazard3-ky023-joystick.svg)](https://crates.io/crates/hazard3-ky023-joystick)
[![docs.rs](https://docs.rs/hazard3-ky023-joystick/badge.svg)](https://docs.rs/hazard3-ky023-joystick)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](LICENSE-MIT)

# hazard3-ky023-joystick

An async `no_std` driver for the **KY-023 two-axis analog joystick**. It reads
the X and Y axes through the RP ADC and the push button through GPIO, with
normalized axis values and a configurable deadzone. It uses the Hazard3 HAL on
RP235x RISC-V cores by default, with optional upstream Embassy support on
RP2040 and RP235x.

## At a glance

- Async ADC reads for both joystick axes.
- Synchronous, active-low button reads.
- Raw ADC values and normalized `[-1.0, 1.0]` axis values.
- Configurable ADC resolution and deadzone.
- `no_std`, allocation-free, and `unsafe`-free.
- Optional `defmt` formatting support.
- Select the Hazard3 HAL or upstream Embassy.

## Hardware

The KY-023 exposes two analog outputs and an active-low push button:

| Pin | Signal | Description |
|---|---|---|
| `VRx` | Analog | X-axis position |
| `VRy` | Analog | Y-axis position |
| `SW` | Digital | Button; low when pressed |
| `GND` | Power | Common ground |
| `VCC` | Power | Module supply |

Example wiring for Raspberry Pi Pico 1 and Pico 2:

| KY-023 | Pico | Function |
|---|---|---|
| `GND` | `GND` | Common ground |
| `VCC` | `3V3(OUT)` | 3.3 V supply |
| `VRx` | `GP26` / `ADC0` | X-axis |
| `VRy` | `GP27` / `ADC1` | Y-axis |
| `SW` | `GP22` | Button input with pull-up |

> **Electrical note:** KY-023 boards may be marked `+5V`, but connect `VCC` to
> 3.3 V when using RP2040/RP235x ADC inputs. Keep the analog outputs within the
> microcontroller's ADC input voltage range.

## Add the dependency

### Hazard3 on RP235xa (default)

The driver and application must use the same HAL. The dependency below is
renamed to `embassy-rp` so application code can use the same import path with
either backend:

```toml
[dependencies]
hazard3-ky023-joystick = "0.2"
embassy-rp = { package = "hazard3-rp", version = "0.2", features = ["rp235xa"] }
```

For RP235xb, disable the driver's default features and select `hal-hazard3`
and `rp235xb`; enable `rp235xb` on the application HAL dependency as well:

```toml
[dependencies]
hazard3-ky023-joystick = { version = "0.2", default-features = false, features = ["hal-hazard3", "rp235xb"] }
embassy-rp = { package = "hazard3-rp", version = "0.2", features = ["rp235xb"] }
```

Use the [Hazard3 Async guide](https://github.com/jorgeandrecastro/hazard3-async)
for the RISC-V target, runtime, executor, and linker setup.

### Upstream Embassy on RP2040

```toml
[dependencies]
hazard3-ky023-joystick = { version = "0.2", default-features = false, features = ["hal-upstream", "rp2040"] }
embassy-rp = { version = "0.10", features = ["rp2040"] }
```

For upstream Embassy on RP235x, replace `rp2040` in both dependencies with
`rp235xa` or `rp235xb`. Select exactly one HAL and one chip. The Hazard3 HAL
supports RP235x only. To enable `defmt` formatting, add `"defmt"` to the
driver's features.

## Quick start

This example reads both axes and the button every 10 ms. It uses the
`embassy-rp` dependency name shown above and assumes the application has a
working runtime, executor, linker, panic handler, and `embassy-time`.

```rust,ignore
#![no_std]
#![no_main]

use embassy_executor::Spawner;
use hazard3_ky023_joystick::{Joystick, JoystickConfig};
use embassy_rp::adc::{Adc, Channel, Config as AdcConfig};
use embassy_rp::bind_interrupts;
use embassy_rp::gpio::{Input, Pull};
use embassy_time::Timer;

bind_interrupts!(struct Irqs {
    ADC_IRQ_FIFO => embassy_rp::adc::InterruptHandler;
});

#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    let peripherals = embassy_rp::init(Default::default());

    let adc = Adc::new(peripherals.ADC, Irqs, AdcConfig::default());
    let x = Channel::new_pin(peripherals.PIN_26, Pull::None);
    let y = Channel::new_pin(peripherals.PIN_27, Pull::None);
    let button = Input::new(peripherals.PIN_22, Pull::Up);
    let mut joystick = Joystick::new(adc, x, y, button, JoystickConfig::default());

    loop {
        let state = joystick.read().await.expect("joystick ADC read failed");
        let (x, y) = state.normalized();
        if state.button_pressed() {
            // Handle the pressed button.
        }
        let _ = (x, y);
        Timer::after_millis(10).await;
    }
}
```

> In Rust code, use the crate identifier `hazard3_ky023_joystick`; Rust
> identifiers use underscores in place of package-name hyphens.
> This example stops on ADC errors; production applications can report or
> recover from them instead.

## Configuration

The default configuration uses the 12-bit ADC resolution and a 5% deadzone.
Use the builder to select another resolution or deadzone:

```rust,ignore
use hazard3_ky023_joystick::{AdcResolution, JoystickConfig};

let config = JoystickConfig::builder()
    .resolution(AdcResolution::Bits12)
    .deadzone(0.08)
    .build::<embassy_rp::adc::Error>()?;
```

The deadzone is a fraction in `[0.0, 0.5)`. Values within it are returned as
zero, and the remaining range is rescaled so the output still reaches `-1.0`
and `1.0`.

## API

### `Joystick<'d>`

| Method | Behavior |
|---|---|
| `Joystick::new(adc, x_channel, y_channel, button, config)` | Takes ownership of the ADC, axis channels, button input, and configuration. |
| `read().await` | Reads both axes and the button; returns `Result<JoystickState, JoystickError<AdcError>>`. |
| `read_axes().await` | Reads the axes without sampling the button; returns `Result<Axis, JoystickError<AdcError>>`. |
| `read_button()` | Reads the button synchronously and returns `ButtonState`. |
| `config()` | Returns a reference to the active `JoystickConfig`. |
| `set_config(config)` | Replaces the active configuration. |
| `release()` | Consumes the driver and returns the ADC, channels, and button input. |

### `JoystickState`

| Member or method | Behavior |
|---|---|
| `normalized()` | Returns `(x, y)` in `[-1.0, 1.0]`. |
| `button_pressed()` | Returns `true` when the button is pressed. |
| `is_idle()` | Returns `true` when both axes are centered and the button is released. |
| `axis` | The `Axis` containing raw and normalized axis values. |
| `button` | The button's `ButtonState`. |

### `Axis`

| Member or method | Behavior |
|---|---|
| `normalized()` | Returns `(x, y)` in `[-1.0, 1.0]`. |
| `is_centered()` | Returns `true` when both axes fall within the configured deadzone. |
| `magnitude()` | Returns displacement magnitude in `[0.0, √2]`. |
| `angle_radians()` | Returns the direction in radians in `[-π, π]`. |
| `raw_x`, `raw_y` | Raw `u16` ADC readings. |
| `x`, `y` | Normalized `f32` axis readings. |

### `JoystickConfig` and `JoystickError`

`JoystickConfig::default()` selects 12-bit resolution and a 5% deadzone.
`JoystickConfig::builder()` creates a `JoystickConfigBuilder`; its `build`
method validates the configuration and returns `JoystickError::InvalidConfig`
for an invalid field.

`JoystickError<AdcError>` has two variants:

- `AdcError(error)` when an ADC conversion fails.
- `InvalidConfig { field }` when configuration validation fails.

## Features

| Feature | Purpose |
|---|---|
| `hal-hazard3` | Selects the Hazard3 HAL (RP235x only). |
| `hal-upstream` | Selects upstream Embassy. |
| `rp2040` | Selects RP2040 for upstream Embassy. |
| `rp235xa` | Selects RP235xa. |
| `rp235xb` | Selects RP235xb. |
| `rp235x` | Alias for `rp235xa`. |
| `defmt` | Enables `defmt` formatting for public data and error types. |

The default features are `hal-hazard3` and `rp235xa`. Select exactly one HAL
and one chip, and do not mix types from different HALs.

## Compatibility

| Component | Support |
|---|---|
| `hazard3-rp` | `0.2` (RP235x RISC-V) |
| `embassy-rp` | `0.10` |
| Microcontrollers | RP2040, RP235xa, RP235xb |
| Rust edition | 2024 |
| Standard library | Not required (`no_std`) |

## License

Licensed under either the [Apache License 2.0](LICENSE-APACHE) or the
[MIT License](LICENSE-MIT), at your option.

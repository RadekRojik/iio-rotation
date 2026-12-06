# iio-rotation

`iio-rotation` is a small Linux utility that **listens to accelerometer events via D-Bus (`iio-sensors` / `SensorProxy`)** and **executes user-defined scripts based on device orientation changes**.

It is primarily intended for **automatic screen and input device rotation** on laptops, tablets, and convertibles — working on both **Wayland and X11**.

The project was **inspired by `iio-hyprland`**. The core idea is similar, but the solution is more general and not tied to any specific compositor.

---

## How it works

The program communicates with the system service:

* **D-Bus service:** `net.hadess.SensorProxy`
* **property:** `AccelerometerOrientation`

Possible orientation values:

* `normal`
* `left-up`
* `right-up`
* `bottom-up`
* `undefined`


Based on the resulting value, the corresponding command from the configuration file is executed.

---

## Characteristics

* **no polling**
* **blocking D-Bus calls**
* minimal CPU usage

The program **does not run in a busy loop**.

As a result:

* CPU usage stays near zero
* suitable for long-running background use
* no periodic sensor querying is required

---

## Configuration

Configuration is done using the **TOML** format.

The program includes a built-in **default configuration**, but a custom config file can be specified using the `-c` argument.

Basic configuration structure:

```toml

[orientation]
normal    = "command"
left-up    = "command"
right-up   = "command"
bottom-up  = "command"
undefined = "command"
```

---

## Example configurations

### Hyprland (`hyprland.toml`)

```toml
[orientation]
normal = "hyprctl keyword --batch \"keyword monitor eDP-1,transform,0; keyword input:touchdevice:transform 0;\""
left-up = "hyprctl keyword --batch \"keyword monitor eDP-1,transform,1; keyword input:touchdevice:transform 1;\""
right-up = "hyprctl keyword --batch \"keyword monitor eDP-1,transform,3; keyword input:touchdevice:transform 3;\""
bottom-up = "hyprctl keyword --batch \"keyword monitor eDP-1,transform,2; keyword input:touchdevice:transform 2;\""
undefined = "notify-send -t 1000 'iio-rotation' 'Some undefined event (orientation unknown)'"
```

---

### Niri (`niri.toml`)

```toml
[orientation]
normal   = "niri msg output eDP-1 transform normal"
left-up   = "niri msg output eDP-1 transform 90"
right-up  = "niri msg output eDP-1 transform 270"
bottom-up = "niri msg output eDP-1 transform 180"
undefined = "notify-send -t 1000 'iio-rotation' 'Some undefined event (orientation unknown)'"
```

---

### wlroots / wlr-randr (`wlroots.toml`)

```toml
[orientation]
normal   = "wlr-randr --output eDP-1 --transform normal"
left-up   = "wlr-randr --output eDP-1 --transform 90"
right-up  = "wlr-randr --output eDP-1 --transform 270"
bottom-up = "wlr-randr --output eDP-1 --transform 180"
undefined = "notify-send -t 1000 'iio-rotation' 'Some undefined event (orientation unknown)'"
```

---

### X11 (`x11.toml`)

```toml
[orientation]
normal = "xrandr --output eDP-1 --rotate normal; xinput set-prop \"Wacom Pen and multitouch sensor Finger touch\" --type=float \"Coordinate Transformation Matrix\" 1 0 0 0 1 0 0 0 1"
right-up = "xrandr --output eDP-1 --rotate right; xinput set-prop \"Wacom Pen and multitouch sensor Finger touch\" --type=float \"Coordinate Transformation Matrix\" 0 1 0 -1 0 1 0 0 1"
left-up = "xrandr --output eDP-1 --rotate left; xinput set-prop \"Wacom Pen and multitouch sensor Finger touch\" --type=float \"Coordinate Transformation Matrix\" 0 -1 1 1 0 0 0 0 1"
bottom-up = "xrandr --output eDP-1 --rotate inverted; xinput set-prop \"Wacom Pen and multitouch sensor Finger touch\" --type=float \"Coordinate Transformation Matrix\" -1 0 1 0 -1 1 0 0 1"
undefined = "notify-send -t 1000 'iio-rotation' 'Some undefined event (orientation unknown)'"
```

---

# iio-rotation – build & configuration guide

This describes how to compile `iio-rotation` from source and where to place configuration files.

---

## Requirements

* Linux system with D-Bus
* `iio-sensor-proxy` running (usually provided by the distribution)
* Rust toolchain (stable)

On most distributions, `iio-sensor-proxy` is already installed on laptops or tablets with an accelerometer.

---

## Installing Rust

If Rust is not installed, the recommended way is via rustup:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

Then restart the shell or run:

```bash
source ~/.cargo/env
```

---

## Building the program

Clone the repository:

```bash
git clone https://codeberg.org/ramael/iio-rotation.git
cd iio-rotation
```

Compile in release mode:

```bash
cargo build --release
```

The resulting binary will be located at:

```
target/release/iio-rotation
```

Optionally install it system-wide:

```bash
sudo install -Dm755 target/release/iio-rotation /usr/local/bin/iio-rotation
```

---

## Configuration files

### Default behavior

If no configuration file is specified using the `-c` option, the program first tries to load the configuration from:

```
~/.config/iio-rotation/config.toml
```

If this file does not exist, the built-in default configuration is used instead.

---

### User configuration directory

Recommended location for user configuration files:

```
~/.config/iio-rotation/
```

Example:

```
~/.config/iio-rotation/hyprland.toml
~/.config/iio-rotation/niri.toml
~/.config/iio-rotation/wlroots.toml
~/.config/iio-rotation/x11.toml
```

Configuration files are normal TOML files and can be freely edited by the user.

---

### Selecting a configuration file

Use the `-c` option to select which configuration file to load:

```bash
iio-rotation -c ~/.config/iio-rotation/hyprland.toml
```

The path is relative to the user’s home directory if not absolute.

---

## Running the program

### Interactive mode (default)

In this mode, the program listens for accelerometer events via D-Bus and reacts to orientation changes:

```bash
iio-rotation -c ~/.config/iio-rotation/hyprland.toml
```

The program blocks while waiting for events and does not consume CPU time unnecessarily.

---

### Test mode

Test mode allows manual testing of configuration files and scripts without using D-Bus.

Example:

```bash
iio-rotation -c hyprland.toml -e normal
iio-rotation -c hyprland.toml -e left-up
iio-rotation -c hyprland.toml -e right-up
iio-rotation -c hyprland.toml -e bottom-up
```

In test mode:

* D-Bus is not used
* debounce is ignored
* only the selected command is executed

This is useful for validating scripts and configuration logic.

---

## Notes

* The program automatically claims and releases the accelerometer via `SensorProxy`.
* All commands from the configuration file are executed via `sh -c`.
* Shell features such as chaining commands or calling external scripts are supported.

## Prebuilt binaries

Prebuilt Linux binaries are available on GitHub Releases.

The always-latest release can be found here:

https://github.com/RadekRojik/iio-rotation/releases/latest

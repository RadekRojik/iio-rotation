// Program iio-rotation read from dbus values iio-sensors of Accelerometer
// and launch [scripts|programs] from user config
//
// Inspired by iio-hyprland, thanks a lot.
//
// Author Radek Rojík aka Ramael
//_______________________________
// d-bus adress
//
// /net/hadess/SensorProxy
// net.hadess.SensorProxy
// methods:
//     ClaimAccelerometer()
//     ReleaseAccelerometer()
// properties:
//     AccelerometerOrientation
//     results:
//         undefined
//         normal
//         bottom-up
//         left-up
//         right-up
//
//

use clap::Parser;
use futures_lite::StreamExt;
use serde::Deserialize;
use std::process::Command;
use std::{fs, path::PathBuf};
use toml::{Table, Value};
use zbus::{Connection, Result, proxy};

#[derive(Parser)]
#[command(name = "iio-rotation")]
#[command(version, about, long_about = None)]
#[command(next_line_help = true)]

struct Cli {
    /// Sets a custom config file
    #[arg(short, long, value_name = "FILE")]
    config: Option<PathBuf>,
    /// Invoke event
    #[arg(
        short,
        long,
        value_name = "undefined|normal|bottom-up|left-up|right-up"
    )]
    event: Option<String>,
}

// Set on SensorProxy properties dbus
#[proxy(
    interface = "net.hadess.SensorProxy",
    default_service = "net.hadess.SensorProxy",
    default_path = "/net/hadess/SensorProxy"
)]
trait SensorProxy {
    fn claim_accelerometer(&self) -> zbus::Result<()>;
    fn release_accelerometer(&self) -> zbus::Result<()>;
    #[zbus(property)]
    fn accelerometer_orientation(&self) -> Result<String>;
    // #[zbus(property)]
    // fn accelerometer_tilt(&self) -> Result<String>;
}

// Struct of configuration
#[derive(Debug, Deserialize)]
struct Config {
    orientation: Orientation,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "kebab-case")]
struct Orientation {
    normal: String,
    undefined: String,
    left_up: String,
    right_up: String,
    bottom_up: String,
}

// Defaul config
const DEFAULT_CONFIG_TOML: &str = r#"
[orientation]
normal = "msg='normal orientation'; printf '%s\n' \"$msg\" | systemd-cat -t iio-rotation 2>/dev/null || logger -t iio-rotation -p user.notice -- \"$msg\""
left-up = "msg='left-up orientation'; printf '%s\n' \"$msg\" | systemd-cat -t iio-rotation 2>/dev/null || logger -t iio-rotation -p user.notice -- \"$msg\""
right-up = "msg='right-up orientation'; printf '%s\n' \"$msg\" | systemd-cat -t iio-rotation 2>/dev/null || logger -t iio-rotation -p user.notice -- \"$msg\""
bottom-up = "msg='bottom-up orientation'; printf '%s\n' \"$msg\" | systemd-cat -t iio-rotation 2>/dev/null || logger -t iio-rotation -p user.notice -- \"$msg\""
undefined = "msg='undefined orientation'; printf '%s\n' \"$msg\" | systemd-cat -t iio-rotation 2>/dev/null || logger -t iio-rotation -p user.notice -- \"$msg\""
"#;

// Merge configs
fn merge(defaults: &mut Table, user: &Table) {
    for (key, default) in defaults.iter_mut() {
        if let Some(value) = user.get(key) {
            match (&mut *default, value) {
                (Value::Table(d), Value::Table(u)) => {
                    merge(d, u);
                }

                (d, u) if d.type_str() == u.type_str() => {
                    *d = u.clone();
                }

                _ => {}
            }
        }
    }
}

fn doit(mezi: &String, config: &Config) {
    let command = match mezi.as_str() {
        "normal" => config.orientation.normal.clone(),
        "bottom-up" => config.orientation.bottom_up.clone(),
        "left-up" => config.orientation.left_up.clone(),
        "right-up" => config.orientation.right_up.clone(),
        _ => config.orientation.undefined.clone(),
    };
    let _output = Command::new("sh")
        .arg("-c")
        .arg(command)
        .spawn()
        .expect("failed to execute process");
}

// ——————————————————————————————————————————————————————————————————
fn main() -> Result<()> {
    let cli = Cli::parse();

    let configpath = cli
        .config
        .unwrap_or(".config/iio-rotation/config.toml".into());
    let mut defaults: Table = toml::from_str(DEFAULT_CONFIG_TOML).unwrap();
    let content = fs::read_to_string(configpath)?;
    let user: Table = toml::from_str(&content).unwrap();
    merge(&mut defaults, &user);
    let config: Config = defaults.try_into().unwrap();

    if let Some(event) = cli.event {
        doit(&event, &config);
        return Ok(());
    }

    zbus::block_on(async {
        let connection = Connection::system().await?;
        let proxy = SensorProxyProxy::new(&connection).await?;
        proxy.claim_accelerometer().await?;
        let mut changes = proxy.receive_accelerometer_orientation_changed().await;
        while let Some(change) = changes.next().await {
            match change.get().await {
                Ok(orientation) => {
                    doit(&orientation, &config);
                }
                Err(e) => {
                    eprintln!("Error while read orientation: {}", e);
                }
            }
        }

        proxy.release_accelerometer().await?;
        Ok(())
    })
}

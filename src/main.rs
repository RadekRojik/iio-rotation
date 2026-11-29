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
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Command;
use std::thread;
use std::time::Duration;
use toml::Value;
use zbus::proxy;
use zbus::proxy::CacheProperties;
use zbus::{Connection, OwnedVariant, Proxy, Result};

// arg parsing
#[derive(Parser)]
#[command(name = "iio-rotation")]
#[command(version, about, long_about = None)]
#[command(next_line_help = true)]

struct Cli {
    /// Sets a custom config file
    #[arg(short, long, value_name = "FILE")]
    config: Option<PathBuf>,
    /// Sets a custom debounce time in ms
    #[arg(short, long, value_name = "TIME")]
    debounce: Option<u64>,
    /// Invoke event
    #[arg(short, long, value_name = "undefined|normal|bottomup|leftup|rightup")]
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
    fn accelerometer_orientation(&self) -> zbus::Result<String>;
}

// Defaul config
const DEFAULT_CONFIG_TOML: &str = r#"
# default debounce
debounce = 300

[orientation]
normal = "msg='normal orientation'; printf '%s\n' \"$msg\" | systemd-cat -t iio-rotation 2>/dev/null || logger -t iio-rotation -p user.notice -- \"$msg\""
leftup = "msg='leftup orientation'; printf '%s\n' \"$msg\" | systemd-cat -t iio-rotation 2>/dev/null || logger -t iio-rotation -p user.notice -- \"$msg\""
rightup = "msg='rightup orientation'; printf '%s\n' \"$msg\" | systemd-cat -t iio-rotation 2>/dev/null || logger -t iio-rotation -p user.notice -- \"$msg\""
bottomup = "msg='bottomup orientation'; printf '%s\n' \"$msg\" | systemd-cat -t iio-rotation 2>/dev/null || logger -t iio-rotation -p user.notice -- \"$msg\""
undefined = "msg='undefined orientation'; printf '%s\n' \"$msg\" | systemd-cat -t iio-rotation 2>/dev/null || logger -t iio-rotation -p user.notice -- \"$msg\""
"#;

#[derive(Debug, Deserialize)]
struct Config {
    debounce: u64,
    orientation: Orientation,
}

#[derive(Deserialize, Debug)]
struct Orientation {
    normal: String,
    undefined: String,
    leftup: String,
    rightup: String,
    bottomup: String,
}

fn merge_with_fallback(base: &mut Value, override_v: &Value, path: &str) {
    use toml::Value::*;

    match (base, override_v) {
        (Table(base_table), Table(override_table)) => {
            for (key, override_val) in override_table {
                let new_path = if path.is_empty() {
                    key.clone()
                } else {
                    format!("{path}.{key}")
                };

                match base_table.get_mut(key) {
                    Some(base_val) => {
                        if matches!(base_val, Table(_)) && matches!(override_val, Table(_)) {
                            merge_with_fallback(base_val, override_val, &new_path);
                        } else if std::mem::discriminant(base_val)
                            == std::mem::discriminant(override_val)
                        {
                            *base_val = override_val.clone();
                        } else {
                            eprintln!(
                                "Config error {new_path}: expect type {}, but found {}. Use default.",
                                type_name(base_val),
                                type_name(override_val)
                            );
                        }
                    }
                    None => {
                        base_table.insert(key.clone(), override_val.clone());
                    }
                }
            }
        }
        _ => {
            // Nope
        }
    }
}

// helper for better naming
fn type_name(v: &Value) -> &'static str {
    match v {
        Value::String(_) => "String",
        Value::Integer(_) => "Integer",
        Value::Float(_) => "Float number",
        Value::Boolean(_) => "Boolean",
        Value::Array(_) => "Array",
        Value::Table(_) => "Table",
        Value::Datetime(_) => "Date/Time",
    }
}

fn load_config(configpath: PathBuf) -> Config {
    let mut config_path = dirs::home_dir().expect("Unable find home directory");
    config_path.push(configpath);

    let mut base: toml::Value = toml::from_str(DEFAULT_CONFIG_TOML).expect("Error default TOML");

    if config_path.exists() {
        if let Ok(content) = std::fs::read_to_string(&config_path) {
            match toml::from_str::<toml::Value>(&content) {
                Ok(user_val) => {
                    merge_with_fallback(&mut base, &user_val, "");
                }
                Err(e) => {
                    eprintln!("Parse error {:?}, ignore it: {e}", config_path);
                }
            }
        } else {
            eprintln!("Config exist, but unable read.");
        }
    }

    let cfg: Config = base
        .try_into()
        .expect("Default TOML not according with Config");

    cfg
}

/// Delete non alphanum chars
fn normalize(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

fn doit(mezi: &String, config: &Config) {
    let command = match mezi.as_str() {
        "normal" => config.orientation.normal.clone(),
        "bottomup" => config.orientation.bottomup.clone(),
        "leftup" => config.orientation.leftup.clone(),
        "rightup" => config.orientation.rightup.clone(),
        _ => config.orientation.undefined.clone(),
    };
    let _output = Command::new("sh")
        .arg("-c")
        .arg(command)
        .spawn()
        .expect("failed to execute process");
}

// *****************   main   *****************

fn main() -> Result<()> {
    let cli = Cli::parse();
    let configpath = cli
        .config
        .unwrap_or(".config/iio-rotation/config.toml".into());
    let mut config = load_config(configpath);

    if let Some(event) = cli.event {
        doit(&event, &config);
        return Ok(());
    }

    if let Some(debounce) = cli.debounce {
        config.debounce = debounce;
    }

    zbus::block_on(async {
        let connection = Connection::system().await?;
        let proxy = SensorProxyProxy::builder(&connection)
            .cache_properties(CacheProperties::No)
            .build()
            .await?;
        proxy.claim_accelerometer().await?;

        let result = monitor_orientation(&proxy, &config).await;
        if let Err(error) = proxy.release_accelerometer().await {
            eprintln!("Unable release_accelerometer: {error}");
        }
        result
    })
}

async fn monitor_orientation(proxy: &SensorProxyProxy<'_>, config: &Config) -> Result<()> {
    let sensor = proxy.inner();
    let props = Proxy::new(
        sensor.connection(),
        sensor.destination().clone(),
        sensor.path().clone(),
        "org.freedesktop.DBus.Properties",
    )
    .await?;

    let mut stream = props
        .receive_signal_with_args("PropertiesChanged", &[(0, sensor.interface().as_str())])
        .await?;
    let mut last = proxy.accelerometer_orientation().await?;

    while let Some(msg) = stream.next().await {
        let (_, changed, _): (String, HashMap<String, OwnedVariant>, Vec<String>) =
            msg.body().deserialize()?;

        if changed.contains_key("AccelerometerOrientation") {
            thread::sleep(Duration::from_millis(config.debounce));

            let current = proxy.accelerometer_orientation().await?;
            if current != last {
                doit(&normalize(&current), config);
                last = current;
            }
        }
    }

    Ok(())
}

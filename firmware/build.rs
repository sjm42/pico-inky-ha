use std::{env, fs, path::PathBuf};

use inky_core::settings::{self, Patch, Settings};

fn main() {
    println!("cargo:rustc-link-search={}", env!("CARGO_MANIFEST_DIR"));
    println!("cargo:rerun-if-changed=memory.x");
    println!("cargo:rerun-if-changed=device.toml");
    println!("cargo:rerun-if-changed=device.example.toml");
    println!("cargo:rerun-if-env-changed=INKY_CONFIG");
    let override_path = env::var_os("INKY_CONFIG");
    let input_path = override_path
        .as_deref()
        .map_or_else(|| std::path::Path::new("device.toml"), std::path::Path::new);
    println!("cargo:rerun-if-changed={}", input_path.display());

    let input = match fs::read_to_string(input_path) {
        Ok(input) => input,
        Err(err) if override_path.is_none() && err.kind() == std::io::ErrorKind::NotFound => {
            println!(
                "cargo:warning=firmware/device.toml is absent; the default Wi-Fi SSID is empty"
            );
            include_str!("device.example.toml").to_owned()
        }
        Err(err) => panic!("cannot read device.toml: {err}"),
    };
    // Report the byte offset without printing lines containing credentials.
    let patch: Patch = toml::from_str(&input).unwrap_or_else(|err| {
        panic!(
            "invalid device configuration near byte {}",
            err.span().map_or(0, |span| span.start)
        )
    });
    let encoded = serde_json::to_vec(&patch).expect("encode device configuration");
    let mut device = Settings::default();
    device.apply(patch);
    device
        .validate(env::var_os("CARGO_FEATURE_MQTT").is_some())
        .unwrap_or_else(|message| panic!("{message}"));
    // The device uses the same bounded parser when reading compiled defaults.
    settings::parse_json(&encoded).unwrap_or_else(|message| panic!("{message}"));
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(out.join("settings.json"), encoded).expect("write generated device configuration");

    println!("cargo:rerun-if-changed=radio/nvram_rp2040.txt");
    let mut nvram = Vec::new();
    for line in include_str!("radio/nvram_rp2040.txt")
        .lines()
        .map(str::trim)
    {
        if !line.is_empty() && !line.starts_with('#') {
            nvram.extend_from_slice(line.as_bytes());
            nvram.push(0);
        }
    }
    nvram.push(0);
    nvram.resize(nvram.len().next_multiple_of(4), 0);
    fs::write(out.join("nvram.bin"), nvram).expect("write CYW43 NVRAM");
}

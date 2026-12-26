mod graphics;

use std::{
    error::Error,
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

use clap::{Args, Parser, Subcommand};
use inky_core::{
    draw::{MAX_DOCUMENT_BYTES, MAX_ELEMENTS},
    framebuffer::{FRAME_BYTES, Frame, render_text},
    protocol::validate_text,
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

#[derive(Parser)]
#[command(version, about = "Convert images and control a Pico Inky Pack")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Convert PNG, JPEG or PBM to a 4,736-byte frame.
    Convert {
        input: PathBuf,
        output: PathBuf,
        #[arg(long, value_enum, default_value = "contain")]
        fit: graphics::Fit,
        #[arg(long, default_value_t = 128)]
        threshold: u8,
        #[arg(long)]
        dither: bool,
    },
    /// Render text locally and save a raw bitmap.
    Text {
        text: String,
        output: PathBuf,
        #[arg(long)]
        large: bool,
        #[arg(long)]
        invert: bool,
    },
    /// Render a JSON drawing locally and save a raw bitmap.
    Draw { input: PathBuf, output: PathBuf },
    /// Generate the seven hardware test patterns.
    Patterns { directory: PathBuf },
    /// Print font metrics and the underlying font names.
    Fonts,
    /// Generate 296 × 128 PNG previews for all installed fonts.
    FontSpecimens { directory: PathBuf },
    /// Write a PNG preview of a raw bitmap.
    Preview { frame: PathBuf, output: PathBuf },
    /// Upload a raw bitmap over HTTP.
    Upload {
        frame: PathBuf,
        #[command(flatten)]
        http: Http,
    },
    /// Submit a graphical document over HTTP.
    SendDraw {
        input: PathBuf,
        #[command(flatten)]
        http: Http,
    },
    /// Download the last known framebuffer.
    Fetch {
        output: PathBuf,
        #[command(flatten)]
        http: Http,
    },
    /// Read the device diagnostics.
    Status {
        #[command(flatten)]
        http: Http,
    },
    /// Read the dimensions, supported drawing operations and limits.
    Capabilities {
        #[command(flatten)]
        http: Http,
    },
    /// Publish a raw bitmap to the device's MQTT command topic (QoS 1).
    #[cfg(feature = "mqtt")]
    Publish {
        frame: PathBuf,
        #[arg(long)]
        broker: String,
        #[arg(long, default_value_t = 1883)]
        port: u16,
        #[arg(long, default_value = "inky/inky/set/bitmap")]
        topic: String,
    },
}

#[derive(Args)]
struct Http {
    /// Device base URL.
    #[arg(long, env = "INKY_URL", default_value = "http://inky.local")]
    url: String,
    /// Use the INKY_TOKEN environment variable to avoid passing the token in arguments.
    #[arg(long, env = "INKY_TOKEN", hide_env_values = true)]
    token: Option<String>,
}

impl Http {
    fn request(&self, method: &str, path: &str, input: Option<(&str, &[u8])>) -> Result<Vec<u8>> {
        let url = format!("{}{}", self.url.trim_end_matches('/'), path);
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .proxy(None)
            .max_redirects(0)
            .timeout_global(Some(Duration::from_secs(10)))
            .http_status_as_error(false)
            .build()
            .into();
        let mut response = match method {
            "GET" => agent.get(&url).call()?,
            _ => {
                let mut request = if method == "PUT" {
                    agent.put(&url)
                } else {
                    agent.post(&url)
                };
                if let Some(token) = &self.token {
                    request = request.header("Authorization", format!("Bearer {token}"));
                }
                let (content_type, body) = input.ok_or("HTTP upload body required")?;
                request.header("Content-Type", content_type).send(body)?
            }
        };
        let status = response.status();
        let body = response
            .body_mut()
            .with_config()
            .limit(8192)
            .read_to_vec()?;
        if !status.is_success() {
            return Err(format!("HTTP {status}: {}", String::from_utf8_lossy(&body)).into());
        }
        Ok(body)
    }
}

fn read_frame(path: &Path) -> Result<Frame> {
    let bytes = fs::read(path)?;
    Frame::from_bytes(&bytes).ok_or_else(|| {
        format!(
            "{} must contain exactly {FRAME_BYTES} bytes",
            path.display()
        )
        .into()
    })
}

fn read_drawing(path: &Path) -> Result<(Vec<u8>, inky_core::draw::Document)> {
    let bytes = fs::read(path)?;
    let document = inky_core::draw::parse(&bytes, MAX_DOCUMENT_BYTES, MAX_ELEMENTS)
        .map_err(|error| format!("invalid drawing: {error:?}"))?;
    Ok((bytes, document))
}

#[cfg(feature = "mqtt")]
fn publish(broker: String, port: u16, topic: String, frame: Frame) -> Result<()> {
    use rumqttc::{Client, Event, Incoming, MqttOptions, QoS};
    use std::{env, time::Instant};

    let moment = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?;
    let mut options = MqttOptions::new(
        format!("inkyctl-{}-{}", std::process::id(), moment.subsec_nanos()),
        broker,
        port,
    );
    options.set_keep_alive(Duration::from_secs(10));
    let username = env::var("INKY_MQTT_USERNAME").ok();
    let password = env::var("INKY_MQTT_PASSWORD").ok();
    match (username, password) {
        (Some(username), password) => {
            options.set_credentials(username, password.unwrap_or_default());
        }
        (None, Some(_)) => return Err("INKY_MQTT_PASSWORD requires INKY_MQTT_USERNAME".into()),
        _ => {}
    }
    let (client, mut connection) = Client::new(options, 2);
    client.publish(topic, QoS::AtLeastOnce, false, frame.0.to_vec())?;
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if let Event::Incoming(Incoming::PubAck(_)) = connection
            .recv_timeout(remaining)
            .map_err(|error| format!("MQTT receive: {error:?}"))??
        {
            println!("Broker acknowledged the bitmap.");
            return Ok(());
        }
    }
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Convert {
            input,
            output,
            fit,
            threshold,
            dither,
        } => {
            fs::write(output, graphics::load(&input, fit, threshold, dither)?.0)?;
        }
        Command::Text {
            text,
            output,
            large,
            invert,
        } => {
            validate_text(&text).map_err(|error| format!("invalid text: {error:?}"))?;
            let mut frame = Frame::WHITE;
            render_text(&mut frame, &text, large, invert);
            fs::write(output, frame.0)?;
        }
        Command::Draw { input, output } => {
            let (_, document) = read_drawing(&input)?;
            let mut frame = Frame::WHITE;
            document.prepare(&mut frame);
            for index in 0..document.len() {
                document.draw_element(index, &mut frame);
            }
            fs::write(output, frame.0)?;
        }
        Command::Patterns { directory } => {
            fs::create_dir_all(&directory)?;
            for name in graphics::PATTERNS {
                let frame = graphics::pattern(name).expect("known test pattern");
                fs::write(directory.join(format!("{name}.bin")), frame.0)?;
            }
        }
        Command::Fonts => {
            println!("ID	Height	Ascent	Descent	Line height	Class	U8g2 source	Glyphs");
            for font in inky_core::fonts::FONTS {
                let info = font.info();
                let class = match (info.monospace, info.numeric_only) {
                    (true, true) => "mono numeric",
                    (true, false) => "mono",
                    (false, true) => "numeric",
                    (false, false) => "proportional",
                };
                println!(
                    "{}	{}	{}	{}	{}	{}	{}	{}",
                    info.id,
                    info.height,
                    info.ascent,
                    info.descent,
                    info.line_height,
                    class,
                    font.source,
                    info.coverage
                );
            }
        }
        Command::FontSpecimens { directory } => {
            fs::create_dir_all(&directory)?;
            graphics::font_specimens(&directory)?;
        }
        Command::Preview { frame, output } => graphics::preview(&read_frame(&frame)?, &output)?,
        Command::Upload { frame, http } => {
            let frame = read_frame(&frame)?;
            let response = http.request(
                "PUT",
                "/display",
                Some(("application/octet-stream", &frame.0)),
            )?;
            println!("{}", String::from_utf8_lossy(&response));
        }
        Command::SendDraw { input, http } => {
            let (bytes, _) = read_drawing(&input)?;
            let response = http.request("POST", "/draw", Some(("application/json", &bytes)))?;
            println!("{}", String::from_utf8_lossy(&response));
        }
        Command::Fetch { output, http } => {
            let frame = http.request("GET", "/display", None)?;
            if frame.len() != FRAME_BYTES {
                return Err("device returned an invalid framebuffer size".into());
            }
            fs::write(output, frame)?;
        }
        Command::Status { http } => {
            println!(
                "{}",
                String::from_utf8(http.request("GET", "/status", None)?)?
            );
        }
        Command::Capabilities { http } => {
            println!(
                "{}",
                String::from_utf8(http.request("GET", "/capabilities", None)?)?
            );
        }
        #[cfg(feature = "mqtt")]
        Command::Publish {
            frame,
            broker,
            port,
            topic,
        } => publish(broker, port, topic, read_frame(&frame)?)?,
    }
    Ok(())
}

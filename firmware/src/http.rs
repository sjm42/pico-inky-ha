use embassy_net::Stack;
use inky_core::{
    capabilities::CAPABILITIES_BYTES,
    draw::InvalidDraw,
    framebuffer::FRAME_BYTES,
    protocol::{Command, JSON_TEXT_BYTES, json_text, validate_frame},
    settings::{MAX_DOCUMENT_BYTES, decode_form},
};
use picoserve::{
    Config, ResponseSent, Router, Server,
    io::Read,
    request::{Headers, Path, Request},
    response::{IntoResponse, Response, ResponseWriter, StatusCode},
    routing::PathRouterService,
};

use crate::{
    config::{self, SaveError},
    diagnostics,
    display::{self, Rejected},
};

#[embassy_executor::task(pool_size = 2)]
pub async fn run(stack: Stack<'static>, slot: u8) {
    let app = Router::from_service(Api(stack));
    let config = Config::default().close_connection_after_response();
    let mut buffer = [0; CONFIG_FORM_BYTES + 1536];
    let mut rx = [0; 2048];
    let mut tx = [0; 2048];
    let _ = Server::new(&app, &config, &mut buffer)
        .listen_and_serve(
            slot,
            stack,
            crate::config::get().http.port,
            &mut rx,
            &mut tx,
        )
        .await;
}

struct Api(Stack<'static>);

#[derive(Clone, Copy)]
enum Endpoint {
    Index,
    Status,
    Capabilities,
    Display,
    Text,
    Draw,
    Clear,
    Refresh,
    Reboot,
    ConfigJson,
    ConfigForm,
}

impl Endpoint {
    fn methods(self) -> &'static str {
        match self {
            Self::Display => "GET, PUT",
            Self::ConfigJson => "PUT",
            Self::Index | Self::Status | Self::Capabilities => "GET",
            _ => "POST",
        }
    }
}

type ApiError = (StatusCode, &'static [u8]);

fn framing(headers: Headers<'_>) -> Result<Option<usize>, ApiError> {
    let mut length = None;
    for (name, value) in headers {
        if name == "transfer-encoding" {
            return Err((StatusCode::BAD_REQUEST, b"transfer encoding is unsupported"));
        }
        if name == "content-length" {
            let text = value.as_str().unwrap_or("");
            if length.is_some() || text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
                return Err((StatusCode::BAD_REQUEST, b"invalid Content-Length"));
            }
            length = Some(text.parse().map_err(|_| {
                (
                    StatusCode::PAYLOAD_TOO_LARGE,
                    b"Content-Length exceeds limit".as_slice(),
                )
            })?);
        }
    }
    Ok(length)
}

fn authorized(headers: Headers<'_>) -> bool {
    let expected = config::get().http.bearer_token.as_str();
    if expected.is_empty() {
        return true;
    }
    let mut auth = headers.iter().filter(|(name, _)| *name == "authorization");
    let Some((_, value)) = auth.next() else {
        return false;
    };
    let Some((scheme, token)) = value.as_str().ok().and_then(|s| s.split_once(' ')) else {
        return false;
    };
    auth.next().is_none() && scheme.eq_ignore_ascii_case("bearer") && token == expected
}

fn media_type(headers: Headers<'_>, expected: &str) -> bool {
    let mut values = headers.iter().filter(|(name, _)| *name == "content-type");
    let Some((_, value)) = values.next() else {
        return false;
    };
    values.next().is_none()
        && value.as_str().ok().is_some_and(|s| {
            s.split(';')
                .next()
                .is_some_and(|mime| mime.trim().eq_ignore_ascii_case(expected))
        })
}

fn same_origin(headers: Headers<'_>) -> bool {
    let Some(origin) = headers.get("origin") else {
        return true;
    };
    let Some(host) = headers.get("host") else {
        return false;
    };
    origin
        .as_str()
        .ok()
        .and_then(|s| s.strip_prefix("http://"))
        .zip(host.as_str().ok())
        .is_some_and(|(origin, host)| origin.eq_ignore_ascii_case(host))
}

fn submitted(result: Result<(), Rejected>) -> (StatusCode, &'static [u8]) {
    match result {
        Ok(()) => (StatusCode::ACCEPTED, b"accepted"),
        Err(Rejected::Busy) => (StatusCode::SERVICE_UNAVAILABLE, b"display queue full"),
        Err(Rejected::Unknown) => (StatusCode::CONFLICT, b"framebuffer unknown"),
        Err(Rejected::Rebooting) => (StatusCode::SERVICE_UNAVAILABLE, b"reboot pending"),
    }
}

const TEXT: &str = "text/plain; charset=utf-8";
const BINARY: &str = "application/octet-stream";
const JSON: &str = "application/json";
const FORM: &str = "application/x-www-form-urlencoded";
const CONFIG_FORM_BYTES: usize = b"config=".len() + 3 * MAX_DOCUMENT_BYTES;

impl PathRouterService for Api {
    async fn call_path_router_service<R: Read, W: ResponseWriter<Error = R::Error>>(
        &self,
        _: &(),
        _: (),
        path: Path<'_>,
        mut request: Request<'_, R>,
        writer: W,
    ) -> Result<ResponseSent, W::Error> {
        macro_rules! send {
            ($status:expr, $body:expr, $type:expr $(, $name:expr, $value:expr)? $(,)?) => {{
                let response = Response::new($status, $body as &[u8])
                    .with_content_type($type)
                    .with_header("Cache-Control", "no-store")
                    $(.with_header($name, $value))?;
                return response.write_to(request.body_connection.finalize().await?, writer).await;
            }};
        }

        let endpoint = match path.encoded() {
            "/" => Endpoint::Index,
            "/status" => Endpoint::Status,
            "/capabilities" => Endpoint::Capabilities,
            "/display" => Endpoint::Display,
            "/text" => Endpoint::Text,
            "/draw" => Endpoint::Draw,
            "/clear" => Endpoint::Clear,
            "/refresh" => Endpoint::Refresh,
            "/reboot" => Endpoint::Reboot,
            "/config" => Endpoint::ConfigJson,
            "/config/form" => Endpoint::ConfigForm,
            _ => send!(StatusCode::NOT_FOUND, b"unknown endpoint", TEXT),
        };
        let method = request.parts.method();
        let modifying = match (endpoint, method) {
            (
                Endpoint::Index | Endpoint::Status | Endpoint::Capabilities | Endpoint::Display,
                "GET",
            ) => false,
            (Endpoint::Display | Endpoint::ConfigJson, "PUT") => true,
            (
                Endpoint::Text
                | Endpoint::Draw
                | Endpoint::Clear
                | Endpoint::Refresh
                | Endpoint::Reboot
                | Endpoint::ConfigForm,
                "POST",
            ) => true,
            _ => send!(
                StatusCode::METHOD_NOT_ALLOWED,
                b"method not allowed",
                TEXT,
                "Allow",
                endpoint.methods()
            ),
        };
        let headers = request.parts.headers();
        let length = match framing(headers) {
            Ok(length) => length,
            Err((status, body)) => send!(status, body, TEXT),
        };
        if !modifying {
            if length.unwrap_or_default() != 0 {
                send!(StatusCode::BAD_REQUEST, b"request body must be empty", TEXT);
            }
            match endpoint {
                Endpoint::Index => send!(
                    StatusCode::OK,
                    include_bytes!("index.html"),
                    "text/html; charset=utf-8",
                ),
                Endpoint::Status => {
                    let mut status = [0; 640];
                    let count = diagnostics::json(self.0, &mut status);
                    send!(StatusCode::OK, &status[..count], JSON);
                }
                Endpoint::Capabilities => {
                    let mut capabilities = [0; CAPABILITIES_BYTES];
                    let count = display::capabilities(&mut capabilities);
                    send!(StatusCode::OK, &capabilities[..count], JSON);
                }
                Endpoint::Display => {
                    let mut frame = [0; FRAME_BYTES];
                    if !display::copy_visible(&mut frame) {
                        send!(StatusCode::CONFLICT, b"framebuffer unknown", TEXT);
                    }
                    send!(StatusCode::OK, &frame, BINARY);
                }
                _ => unreachable!(),
            }
        }
        let http = &config::get().http;
        if matches!(endpoint, Endpoint::ConfigJson | Endpoint::ConfigForm)
            && http.bearer_token.is_empty()
        {
            send!(
                StatusCode::FORBIDDEN,
                b"settings updates require a configured bearer token",
                TEXT
            );
        }
        if matches!(endpoint, Endpoint::Reboot) && !http.allow_reboot {
            send!(StatusCode::FORBIDDEN, b"HTTP reboot is disabled", TEXT);
        }
        if !authorized(headers) {
            send!(
                StatusCode::UNAUTHORIZED,
                b"bearer token required",
                TEXT,
                "WWW-Authenticate",
                "Bearer"
            );
        }
        if !same_origin(headers) {
            send!(StatusCode::FORBIDDEN, b"cross-origin write forbidden", TEXT);
        }

        let result = match endpoint {
            Endpoint::Display
            | Endpoint::Text
            | Endpoint::Draw
            | Endpoint::ConfigJson
            | Endpoint::ConfigForm => {
                let (max, content_type) = match endpoint {
                    Endpoint::Display => (FRAME_BYTES, BINARY),
                    Endpoint::Draw => (config::get().display.max_draw_bytes, JSON),
                    Endpoint::ConfigJson => (MAX_DOCUMENT_BYTES, JSON),
                    Endpoint::ConfigForm => (CONFIG_FORM_BYTES, FORM),
                    _ => (JSON_TEXT_BYTES, JSON),
                };
                if !media_type(headers, content_type) {
                    send!(
                        StatusCode::UNSUPPORTED_MEDIA_TYPE,
                        b"unexpected Content-Type",
                        TEXT
                    );
                }
                let Some(length) = length else {
                    send!(
                        StatusCode::LENGTH_REQUIRED,
                        b"Content-Length required",
                        TEXT
                    );
                };
                if length > max
                    || !request
                        .body_connection
                        .body()
                        .entire_body_fits_into_buffer()
                {
                    send!(
                        StatusCode::PAYLOAD_TOO_LARGE,
                        b"request exceeds buffer",
                        TEXT
                    );
                }
                let body = match request.body_connection.body().read_all().await {
                    Ok(body) => body,
                    Err(_) => send!(StatusCode::BAD_REQUEST, b"incomplete body", TEXT),
                };
                if matches!(endpoint, Endpoint::ConfigJson | Endpoint::ConfigForm) {
                    let bytes = if matches!(endpoint, Endpoint::ConfigForm) {
                        match decode_form(body) {
                            Ok(decoded) => decoded,
                            Err(message) => {
                                send!(StatusCode::BAD_REQUEST, message.as_bytes(), TEXT)
                            }
                        }
                    } else {
                        body
                    };
                    if bytes.len() > MAX_DOCUMENT_BYTES {
                        send!(
                            StatusCode::PAYLOAD_TOO_LARGE,
                            b"settings document exceeds byte limit",
                            TEXT
                        );
                    }
                    if display::status().reboot_pending {
                        send!(StatusCode::CONFLICT, b"reboot already pending", TEXT);
                    }
                    match config::save(bytes) {
                        Ok(()) => {
                            display::schedule_reboot();
                            send!(
                                StatusCode::ACCEPTED,
                                b"settings saved; restart scheduled",
                                TEXT
                            );
                        }
                        Err(SaveError::Invalid(message)) => {
                            send!(StatusCode::BAD_REQUEST, message.as_bytes(), TEXT);
                        }
                        Err(SaveError::Flash) => {
                            send!(
                                StatusCode::INTERNAL_SERVER_ERROR,
                                b"could not save settings",
                                TEXT
                            );
                        }
                    }
                } else if matches!(endpoint, Endpoint::Display) {
                    let Ok(bytes) = validate_frame(body) else {
                        send!(
                            StatusCode::BAD_REQUEST,
                            b"bitmap must contain exactly 4736 bytes",
                            TEXT
                        );
                    };
                    display::submit(Command::Bitmap(bytes))
                } else if matches!(endpoint, Endpoint::Draw) {
                    match display::parse_draw(body) {
                        Ok(document) => display::submit_draw(document),
                        Err(error) => {
                            let detail = match error {
                                InvalidDraw::Size => b"drawing exceeds byte limit".as_slice(),
                                InvalidDraw::Json => b"invalid drawing JSON or unsupported element",
                                InvalidDraw::Version => b"unsupported drawing protocol version",
                                InvalidDraw::Background => b"background must be black or white",
                                InvalidDraw::ElementLimit => b"too many drawing elements",
                                InvalidDraw::Font(_) => b"unknown font identifier",
                                InvalidDraw::Element(_) => {
                                    b"drawing element has out-of-range parameters"
                                }
                            };
                            send!(StatusCode::BAD_REQUEST, detail, TEXT);
                        }
                    }
                } else {
                    let Ok(text) = json_text(body) else {
                        send!(
                            StatusCode::BAD_REQUEST,
                            b"invalid text JSON or text limit exceeded",
                            TEXT
                        );
                    };
                    display::submit(Command::Text(&text))
                }
            }
            _ => {
                if length.unwrap_or_default() != 0 {
                    send!(StatusCode::BAD_REQUEST, b"request body must be empty", TEXT);
                }
                match endpoint {
                    Endpoint::Clear => display::submit(Command::Clear),
                    Endpoint::Refresh => display::submit(Command::Refresh),
                    Endpoint::Reboot => {
                        if !display::schedule_reboot() {
                            send!(StatusCode::CONFLICT, b"reboot already pending", TEXT);
                        }
                        send!(StatusCode::ACCEPTED, b"reboot scheduled", TEXT);
                    }
                    _ => unreachable!(),
                }
            }
        };
        let (status, body) = submitted(result);
        if status == StatusCode::SERVICE_UNAVAILABLE {
            send!(status, body, TEXT, "Retry-After", "3");
        }
        send!(status, body, TEXT);
    }
}

use core::{cell::Cell, fmt::Write};

use embassy_net::Stack;
use embassy_sync::blocking_mutex::{Mutex, raw::ThreadModeRawMutex};
use embassy_time::{Duration, Instant, Timer};
use heapless::String;
use inky_core::protocol::Status;

use crate::{config, display};

pub static RSSI: Mutex<ThreadModeRawMutex, Cell<Option<i32>>> = Mutex::new(Cell::new(None));
pub static MQTT_ONLINE: Mutex<ThreadModeRawMutex, Cell<bool>> = Mutex::new(Cell::new(false));
pub static MQTT_REJECTED: Mutex<ThreadModeRawMutex, Cell<u32>> = Mutex::new(Cell::new(0));
pub static BUTTON_DROPPED: Mutex<ThreadModeRawMutex, Cell<u32>> = Mutex::new(Cell::new(0));

#[cfg(feature = "mqtt")]
pub fn increment(counter: &Mutex<ThreadModeRawMutex, Cell<u32>>) {
    counter.lock(|n| n.set(n.get().saturating_add(1)));
}

pub fn json(stack: Stack<'_>, output: &mut [u8]) -> usize {
    let config = config::get();
    let display = display::status();
    let connected = stack.is_link_up();
    let mut ip = String::<15>::new();
    if connected && let Some(config) = stack.config_v4() {
        let _ = write!(ip, "{}", config.address.address());
    }
    let status = Status {
        firmware: env!("CARGO_PKG_VERSION"),
        hostname: config.wifi.hostname.as_str(),
        uptime_s: Instant::now().as_secs(),
        wifi_connected: connected,
        ip: (!ip.is_empty()).then_some(ip.as_str()),
        rssi_dbm: if connected {
            RSSI.lock(Cell::get)
        } else {
            None
        },
        mqtt_connected: MQTT_ONLINE.lock(Cell::get),
        framebuffer_known: display.known,
        display: display.status,
        error: display.error,
        last_refresh_uptime_s: display.last_refresh_uptime_s,
        refresh_count: display.refresh_count,
        skipped_count: display.skipped_count,
        pending: display.pending,
        reboot_pending: display.reboot_pending,
        mqtt_commands_rejected: MQTT_REJECTED.lock(Cell::get),
        button_events_dropped: BUTTON_DROPPED.lock(Cell::get),
        local_page: display.local_page,
        local_page_count: config.buttons.pages.len(),
        configuration_writes_enabled: !config.http.bearer_token.is_empty(),
    };
    serde_json_core::to_slice(&status, output).expect("status buffer capacity")
}

#[embassy_executor::task]
pub async fn supervise(mut watchdog: embassy_rp::watchdog::Watchdog) -> ! {
    let timeout = Duration::from_secs(8);
    watchdog.start(timeout);
    loop {
        watchdog.feed(timeout);
        Timer::after_millis(250).await;
        if display::ready_to_reboot() {
            // Give HTTP response or MQTT acknowledgement time to leave the device.
            Timer::after_millis(500).await;
            watchdog.trigger_reset();
            core::future::pending::<()>().await;
        }
    }
}

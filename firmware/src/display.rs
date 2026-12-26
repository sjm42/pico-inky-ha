use core::cell::RefCell;

use embassy_sync::{
    blocking_mutex::{Mutex, raw::ThreadModeRawMutex},
    signal::Signal,
};
use embassy_time::{Duration, Instant, Timer};
use heapless::String;
use inky_core::{
    draw::Document,
    framebuffer::{FRAME_BYTES, Frame, render_text},
    protocol::{Command, TEXT_BYTES},
    refresh::{Refresh, plan},
    settings::PageStep,
};

use crate::{config, panel::Panel};

static WAKE: Signal<ThreadModeRawMutex, ()> = Signal::new();
static SHARED: Mutex<ThreadModeRawMutex, RefCell<Shared>> = Mutex::new(RefCell::new(Shared {
    shown: Frame::WHITE,
    staged: Frame::WHITE,
    shown_text: String::new(),
    shown_page: None,
    staged_text: String::new(),
    pending: None,
    staged_drawing: None,
    known: false,
    active: false,
    error: None,
    refresh_count: 0,
    skipped_count: 0,
    last_refresh_uptime_s: None,
    reboot_pending: false,
    text_revision: 0,
}));

struct Shared {
    shown: Frame,
    staged: Frame,
    shown_text: String<TEXT_BYTES>,
    shown_page: Option<usize>,
    staged_text: String<TEXT_BYTES>,
    pending: Option<Pending>,
    staged_drawing: Option<Document>,
    known: bool,
    active: bool,
    error: Option<&'static str>,
    refresh_count: u32,
    skipped_count: u32,
    last_refresh_uptime_s: Option<u64>,
    reboot_pending: bool,
    text_revision: u32,
}

#[derive(Clone, Copy)]
enum Pending {
    Frame,
    Refresh,
    Drawing,
    Page(PageStep),
}

#[derive(Clone, Copy)]
pub struct DisplayStatus {
    pub known: bool,
    pub status: &'static str,
    pub error: Option<&'static str>,
    pub refresh_count: u32,
    pub skipped_count: u32,
    pub last_refresh_uptime_s: Option<u64>,
    pub pending: bool,
    pub reboot_pending: bool,
    pub local_page: Option<usize>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Rejected {
    Busy,
    Unknown,
    Rebooting,
}

pub fn submit(command: Command<'_>) -> Result<(), Rejected> {
    SHARED.lock(|shared| {
        let mut state = shared.borrow_mut();
        if state.reboot_pending {
            return Err(Rejected::Rebooting);
        }
        if state.pending.is_some() {
            return Err(Rejected::Busy);
        }
        let force = matches!(command, Command::Refresh);
        if force && !state.known {
            return Err(Rejected::Unknown);
        }
        match command {
            Command::Refresh => {}
            Command::Text(request) => {
                command.render(&mut state.staged);
                state.staged_text = request.text.clone();
            }
            _ => {
                command.render(&mut state.staged);
                state.staged_text.clear();
            }
        }
        state.pending = Some(if force {
            Pending::Refresh
        } else {
            Pending::Frame
        });
        WAKE.signal(());
        Ok(())
    })
}

pub fn submit_draw(document: Document) -> Result<(), Rejected> {
    SHARED.lock(|shared| {
        let mut state = shared.borrow_mut();
        if state.reboot_pending {
            return Err(Rejected::Rebooting);
        }
        if state.pending.is_some() {
            return Err(Rejected::Busy);
        }
        state.staged_drawing = Some(document);
        state.pending = Some(Pending::Drawing);
        WAKE.signal(());
        Ok(())
    })
}

pub fn submit_page(step: PageStep) -> Result<(), Rejected> {
    SHARED.lock(|shared| {
        let mut state = shared.borrow_mut();
        if state.reboot_pending {
            return Err(Rejected::Rebooting);
        }
        if state.pending.is_some() {
            return Err(Rejected::Busy);
        }
        if !config::get().buttons.pages.is_empty() {
            state.pending = Some(Pending::Page(step));
            WAKE.signal(());
        }
        Ok(())
    })
}

pub fn parse_draw(bytes: &[u8]) -> Result<Document, inky_core::draw::InvalidDraw> {
    let display = &config::get().display;
    inky_core::draw::parse(bytes, display.max_draw_bytes, display.max_draw_elements)
}

pub fn capabilities(out: &mut [u8]) -> usize {
    let display = &config::get().display;
    inky_core::capabilities::encode(
        display.max_draw_bytes,
        display.max_draw_elements,
        display.max_partial_refreshes != 0,
        out,
    )
}

pub fn status() -> DisplayStatus {
    SHARED.lock(|shared| {
        let state = shared.borrow();
        let status = if state.active {
            "refreshing"
        } else if state.error.is_some() {
            "error"
        } else if state.pending.is_some() {
            "queued"
        } else if state.known {
            "ready"
        } else {
            "unknown"
        };
        DisplayStatus {
            known: state.known,
            status,
            error: state.error,
            refresh_count: state.refresh_count,
            skipped_count: state.skipped_count,
            last_refresh_uptime_s: state.last_refresh_uptime_s,
            pending: state.pending.is_some(),
            reboot_pending: state.reboot_pending,
            local_page: state.shown_page.map(|page| page + 1),
        }
    })
}

pub fn copy_visible(dest: &mut [u8; FRAME_BYTES]) -> bool {
    SHARED.lock(|shared| {
        let state = shared.borrow();
        if !state.known {
            return false;
        }
        dest.copy_from_slice(&state.shown.0);
        true
    })
}

#[cfg(feature = "mqtt")]
pub fn visible_text() -> (String<TEXT_BYTES>, u32) {
    SHARED.lock(|shared| {
        let state = shared.borrow();
        (state.shown_text.clone(), state.text_revision)
    })
}

pub fn schedule_reboot() -> bool {
    SHARED.lock(|shared| {
        let mut state = shared.borrow_mut();
        if state.reboot_pending {
            return false;
        }
        state.reboot_pending = true;
        true
    })
}

pub fn ready_to_reboot() -> bool {
    SHARED.lock(|shared| {
        let state = shared.borrow();
        state.reboot_pending && !state.active && state.pending.is_none()
    })
}

#[embassy_executor::task]
pub async fn run(mut panel: Panel) -> ! {
    let settings = config::get();
    let display = &settings.display;
    let pages = &settings.buttons.pages;
    let mut next = Instant::now();
    let mut remaining = display.max_partial_refreshes;
    let mut frame = Frame::WHITE;
    let mut text = String::new();
    loop {
        WAKE.wait().await;
        Timer::at(next).await;
        let (pending, drawing, page) = SHARED.lock(|shared| {
            let mut state = shared.borrow_mut();
            let pending = state
                .pending
                .take()
                .expect("display signal without command");
            let mut page = None;
            match pending {
                Pending::Refresh if !state.known => return (None, None, None),
                Pending::Refresh => {
                    frame.0.copy_from_slice(&state.shown.0);
                    text.clone_from(&state.shown_text);
                    page = state.shown_page;
                }
                Pending::Frame => {
                    frame.0.copy_from_slice(&state.staged.0);
                    text.clone_from(&state.staged_text);
                }
                Pending::Drawing => text.clear(),
                Pending::Page(step) => page = step.select(state.shown_page, pages.len()),
            }
            state.active = true;
            (Some(pending), state.staged_drawing.take(), page)
        });
        let Some(pending) = pending else {
            // A refresh queued during a prior update cannot use failed panel contents.
            continue;
        };
        if let Pending::Page(_) = pending
            && let Some(local) = page.and_then(|index| pages.get(index))
        {
            text.clone_from(&local.text);
            render_text(&mut frame, &text, local.large, local.invert);
        }
        if let Some(drawing) = drawing {
            drawing.prepare(&mut frame);
            for index in 0..drawing.len() {
                drawing.draw_element(index, &mut frame);
                embassy_futures::yield_now().await;
            }
        }
        let mode = SHARED.lock(|shared| {
            let mut state = shared.borrow_mut();
            let force = matches!(pending, Pending::Refresh);
            let mode = plan(
                state.known.then_some(&state.shown),
                &frame,
                force,
                remaining,
            );
            if mode == Refresh::Skip {
                state.active = false;
                state.skipped_count = state.skipped_count.saturating_add(1);
                state.shown_page = page;
                set_text(&mut state, &text);
            }
            mode
        });
        if mode == Refresh::Skip {
            continue;
        }
        next = Instant::now() + Duration::from_millis(display.min_interval_ms);
        let result = panel.update(&frame, mode).await;
        SHARED.lock(|shared| {
            let mut state = shared.borrow_mut();
            state.active = false;
            match result {
                Ok(()) => {
                    state.shown.0.copy_from_slice(&frame.0);
                    state.known = true;
                    state.error = None;
                    state.refresh_count = state.refresh_count.saturating_add(1);
                    state.last_refresh_uptime_s = Some(Instant::now().as_secs());
                    state.shown_page = page;
                    set_text(&mut state, &text);
                    remaining = if mode == Refresh::Full {
                        display.max_partial_refreshes
                    } else {
                        remaining - 1
                    };
                }
                Err(error) => {
                    defmt::warn!("display update failed: {}", error);
                    state.known = false;
                    state.shown_page = None;
                    state.error = Some(error.message());
                    set_text(&mut state, &String::new());
                }
            }
        });
    }
}

fn set_text(state: &mut Shared, text: &String<TEXT_BYTES>) {
    if state.shown_text != *text {
        state.shown_text.clone_from(text);
        state.text_revision = state.text_revision.wrapping_add(1);
    }
}

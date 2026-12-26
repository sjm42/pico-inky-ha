use core::cell::RefCell;
use embassy_rp::{
    Peri,
    flash::{Blocking, ERASE_SIZE, Flash, PAGE_SIZE},
    peripherals::FLASH,
};
use embassy_sync::{
    blocking_mutex::{Mutex, raw::ThreadModeRawMutex},
    once_lock::OnceLock,
};
use inky_core::settings::{
    self, MAX_DOCUMENT_BYTES, Settings,
    record::{self, HEADER_BYTES, Header},
};

const FLASH_BYTES: usize = 2 * 1024 * 1024;
const SETTINGS_START: u32 = (FLASH_BYTES - 2 * ERASE_SIZE) as u32;
type FlashDevice = Flash<'static, FLASH, Blocking, FLASH_BYTES>;

struct Storage {
    flash: FlashDevice,
    latest: Option<Record>,
}

#[derive(Clone, Copy)]
struct Record {
    slot: u32,
    sequence: u32,
}

static DEVICE: OnceLock<Settings> = OnceLock::new();
static STORAGE: Mutex<ThreadModeRawMutex, RefCell<Option<Storage>>> =
    Mutex::new(RefCell::new(None));

pub fn init(flash: Peri<'static, FLASH>, use_defaults: bool) {
    let mut flash = Flash::new_blocking(flash);
    let mut bytes = [0; MAX_DOCUMENT_BYTES];
    let mut latest = None;
    let mut selected = None;
    for slot in 0..2 {
        let Some((record, body)) = read_record(&mut flash, slot, &mut bytes) else {
            continue;
        };
        if latest.is_none_or(|old: Record| record::newer(record.sequence, old.sequence)) {
            latest = Some(record);
        }
        if !use_defaults
            && let Ok(config) = effective(body)
            && selected
                .as_ref()
                .is_none_or(|(old, _): &(Record, Settings)| {
                    record::newer(record.sequence, old.sequence)
                })
        {
            selected = Some((record, config));
        }
    }
    let config = match selected {
        Some((record, config)) => {
            latest = Some(record);
            config
        }
        None => compiled(),
    };
    assert!(DEVICE.init(config).is_ok());
    STORAGE.lock(|storage| *storage.borrow_mut() = Some(Storage { flash, latest }));
}

pub fn get() -> &'static Settings {
    DEVICE.try_get().expect("settings initialized before tasks")
}

fn compiled() -> Settings {
    let mut config = Settings::default();
    let bytes = include_bytes!(concat!(env!("OUT_DIR"), "/settings.json"));
    config.apply(settings::parse_json(bytes).expect("validated compiled settings"));
    config
}

fn effective(raw: &[u8]) -> Result<Settings, &'static str> {
    let patch = settings::parse_json(raw)?;
    let mut config = compiled();
    config.apply(patch);
    config.validate(cfg!(feature = "mqtt"))?;
    Ok(config)
}

pub enum SaveError {
    Invalid(&'static str),
    Flash,
}

pub fn save(body: &[u8]) -> Result<(), SaveError> {
    effective(body).map_err(SaveError::Invalid)?;
    STORAGE.lock(|storage| {
        let mut storage = storage.borrow_mut();
        let Storage { flash, latest } = storage.as_mut().expect("flash initialized before HTTP");
        let (slot, sequence) = latest.map_or((0, 1), |last| {
            (1 - last.slot, last.sequence.wrapping_add(1))
        });
        let start = offset(slot);
        flash
            .blocking_erase(start, start + ERASE_SIZE as u32)
            .map_err(|_| SaveError::Flash)?;
        flash
            .blocking_write(start + PAGE_SIZE as u32, body)
            .map_err(|_| SaveError::Flash)?;
        let mut check = [0; MAX_DOCUMENT_BYTES];
        flash
            .blocking_read(start + PAGE_SIZE as u32, &mut check[..body.len()])
            .map_err(|_| SaveError::Flash)?;
        if check[..body.len()] != *body {
            return Err(SaveError::Flash);
        }
        let header = Header::encode(sequence, body);
        // The metadata lives in its own page and is written only after the body verifies.
        flash
            .blocking_write(start, &header)
            .map_err(|_| SaveError::Flash)?;
        if read_record(flash, slot, &mut check).is_none() {
            return Err(SaveError::Flash);
        }
        *latest = Some(Record { slot, sequence });
        Ok(())
    })
}

fn offset(slot: u32) -> u32 {
    SETTINGS_START + slot * ERASE_SIZE as u32
}

fn read_record<'a>(
    flash: &mut FlashDevice,
    slot: u32,
    bytes: &'a mut [u8; MAX_DOCUMENT_BYTES],
) -> Option<(Record, &'a [u8])> {
    let start = offset(slot);
    let mut header = [0; HEADER_BYTES];
    flash.blocking_read(start, &mut header).ok()?;
    let header = Header::decode(header)?;
    let body = bytes.get_mut(..header.len)?;
    flash.blocking_read(start + PAGE_SIZE as u32, body).ok()?;
    header.matches(body).then_some((
        Record {
            slot,
            sequence: header.sequence,
        },
        body,
    ))
}

const _: () = assert!(MAX_DOCUMENT_BYTES <= ERASE_SIZE - PAGE_SIZE);

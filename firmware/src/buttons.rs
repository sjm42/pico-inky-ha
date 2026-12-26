use embassy_rp::gpio::Input;
use embassy_time::Duration;
use embassy_time::Ticker;
use inky_core::{
    protocol::Command,
    settings::{Action, PageStep},
};

use crate::{config, display};

#[cfg(feature = "mqtt")]
use embassy_sync::{blocking_mutex::raw::ThreadModeRawMutex, channel::Channel};

#[cfg(feature = "mqtt")]
pub static EVENTS: Channel<ThreadModeRawMutex, &'static str, 8> = Channel::new();

#[embassy_executor::task]
pub async fn run(mut inputs: [Input<'static>; 3]) -> ! {
    let mappings = &config::get().buttons.mapping;
    let mut stable = [false; 3];
    let mut samples = [0; 3];
    for (state, input) in stable.iter_mut().zip(&inputs) {
        *state = input.is_low();
    }
    let mut ticker = Ticker::every(Duration::from_millis(10));
    loop {
        ticker.next().await;
        for (index, input) in inputs.iter_mut().enumerate() {
            let pressed = input.is_low();
            if stable[index] == pressed {
                samples[index] = 0;
            } else {
                samples[index] += 1;
                if samples[index] == 3 {
                    stable[index] = pressed;
                    samples[index] = 0;
                    if pressed {
                        let name = ["A", "B", "C"][index];
                        defmt::debug!("button {} pressed", name);
                        let button = mappings[index];
                        #[cfg(feature = "mqtt")]
                        if button.mqtt
                            && crate::diagnostics::MQTT_ONLINE.lock(core::cell::Cell::get)
                            && EVENTS.try_send(name).is_err()
                        {
                            crate::diagnostics::increment(&crate::diagnostics::BUTTON_DROPPED);
                        }
                        let result = match button.action {
                            Action::None => Ok(()),
                            Action::PreviousPage => display::submit_page(PageStep::Previous),
                            Action::NextPage => display::submit_page(PageStep::Next),
                            Action::Refresh => display::submit(Command::Refresh),
                            Action::Clear => display::submit(Command::Clear),
                        };
                        if result.is_err() {
                            defmt::debug!("button {} local action was not accepted", name);
                        }
                    }
                }
            }
        }
    }
}

#![no_std]
#![no_main]

mod buttons;
mod config;
mod diagnostics;
mod display;
mod http;
mod mdns;
#[cfg(feature = "mqtt")]
mod mqtt;
mod panel;
mod wifi;

use cyw43_pio::{DEFAULT_CLOCK_DIVIDER, PioSpi};
use defmt_rtt as _;
use embassy_executor::Spawner;
use embassy_net::StackResources;
use embassy_rp::{
    bind_interrupts,
    clocks::RoscRng,
    dma,
    gpio::{Input, Level, Output, Pull},
    peripherals::{DMA_CH0, DMA_CH1, PIO0},
    pio::{InterruptHandler, Pio},
    spi,
    watchdog::Watchdog,
};
use panic_probe as _;
use static_cell::StaticCell;

use crate::panel::Panel;

bind_interrupts!(struct Irqs {
    PIO0_IRQ_0 => InterruptHandler<PIO0>;
    DMA_IRQ_0 => dma::InterruptHandler<DMA_CH0>, dma::InterruptHandler<DMA_CH1>;
});

type RadioSpi = cyw43::SpiBus<Output<'static>, PioSpi<'static, PIO0, 0>>;

#[embassy_executor::task]
async fn run_radio(runner: cyw43::Runner<'static, RadioSpi>) -> ! {
    runner.run().await
}

#[embassy_executor::main(
    executor = "embassy_rp::executor::Executor",
    entry = "cortex_m_rt::entry"
)]
async fn main(spawner: Spawner) {
    use cyw43::aligned_bytes;
    use portable_atomic as _;

    let p = embassy_rp::init(Default::default());
    let inputs = [
        Input::new(p.PIN_12, Pull::Up),
        Input::new(p.PIN_13, Pull::Up),
        Input::new(p.PIN_14, Pull::Up),
    ];
    // Holding A and C through boot temporarily selects the compiled settings.
    embassy_time::Timer::after_millis(30).await;
    config::init(p.FLASH, inputs[0].is_low() && inputs[2].is_low());
    let settings = config::get();
    let mut spi_config = spi::Config::default();
    spi_config.frequency = 12_000_000;
    let panel = Panel::new(
        spi::Spi::new_txonly(p.SPI0, p.PIN_18, p.PIN_19, p.DMA_CH1, Irqs, spi_config),
        Output::new(p.PIN_17, Level::High),
        Output::new(p.PIN_20, Level::Low),
        Output::new(p.PIN_21, Level::High),
        Input::new(p.PIN_26, Pull::Up),
    );
    spawner.spawn(display::run(panel).unwrap());
    spawner.spawn(buttons::run(inputs).unwrap());
    spawner.spawn(diagnostics::supervise(Watchdog::new(p.WATCHDOG)).unwrap());

    if settings.wifi.ssid.is_empty() {
        defmt::warn!("Wi-Fi SSID is empty; network services disabled");
        return;
    }
    let firmware = aligned_bytes!("../radio/43439A0.bin");
    let clm = aligned_bytes!("../radio/43439A0_clm.bin");
    let nvram = aligned_bytes!(concat!(env!("OUT_DIR"), "/nvram.bin"));
    let pwr = Output::new(p.PIN_23, Level::Low);
    let cs = Output::new(p.PIN_25, Level::High);
    let mut pio = Pio::new(p.PIO0, Irqs);
    let spi = PioSpi::new(
        &mut pio.common,
        pio.sm0,
        DEFAULT_CLOCK_DIVIDER,
        pio.irq0,
        cs,
        p.PIN_24,
        p.PIN_29,
        dma::Channel::new(p.DMA_CH0, Irqs),
    );

    static RADIO: StaticCell<cyw43::State> = StaticCell::new();
    let (device, mut control, radio) = cyw43::new(
        RADIO.init_with(cyw43::State::new),
        pwr,
        spi,
        firmware,
        nvram,
    )
    .await;
    spawner.spawn(run_radio(radio).unwrap());
    control.init(clm).await;
    control
        .set_power_management(cyw43::PowerManagementMode::None)
        .await;

    let mdns_enabled = settings.wifi.mdns
        && control
            .add_multicast_address([1, 0, 0x5e, 0, 0, 0xfb])
            .await
            .is_ok();
    static STACK: StaticCell<StackResources<8>> = StaticCell::new();
    let (stack, runner) = embassy_net::new(
        device,
        wifi::net_config(),
        STACK.init_with(StackResources::new),
        RoscRng.next_u64(),
    );
    spawner.spawn(wifi::run_net(runner).unwrap());
    spawner.spawn(wifi::manage(control, stack).unwrap());
    if settings.http.enabled {
        spawner.spawn(http::run(stack, 0).unwrap());
        spawner.spawn(http::run(stack, 1).unwrap());
    }
    if mdns_enabled {
        spawner.spawn(mdns::run(stack).unwrap());
    }
    #[cfg(feature = "mqtt")]
    if settings.mqtt.enabled {
        spawner.spawn(mqtt::run(stack).unwrap());
    }
}

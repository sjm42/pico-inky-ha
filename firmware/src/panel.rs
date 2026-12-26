//! UC8151 register sequence adapted from Pimoroni and uc8151-rs.
//! See LICENSES/UC8151-MIT.txt for the upstream license.

use embassy_rp::{
    gpio::{Input, Output},
    peripherals::SPI0,
    spi::{Async, Spi},
};
use embassy_time::{Duration, Timer, with_timeout};
use inky_core::{
    framebuffer::{Frame, HEIGHT, WIDTH},
    refresh::{Refresh, Window},
};

#[derive(Clone, Copy, defmt::Format)]
pub enum PanelError {
    Busy,
    Spi,
}

impl PanelError {
    pub fn message(self) -> &'static str {
        match self {
            Self::Busy => "busy_timeout",
            Self::Spi => "spi_error",
        }
    }
}

pub struct Panel {
    spi: Spi<'static, SPI0, Async>,
    cs: Output<'static>,
    dc: Output<'static>,
    reset: Output<'static>,
    busy: Input<'static>,
    initialized: bool,
}

impl Panel {
    pub fn new(
        spi: Spi<'static, SPI0, Async>,
        cs: Output<'static>,
        dc: Output<'static>,
        reset: Output<'static>,
        busy: Input<'static>,
    ) -> Self {
        Self {
            spi,
            cs,
            dc,
            reset,
            busy,
            initialized: false,
        }
    }

    async fn ready(&mut self) -> Result<(), PanelError> {
        // Allow BUSY to assert after a command before sampling it.
        Timer::after_millis(2).await;
        with_timeout(Duration::from_secs(12), self.busy.wait_for_high())
            .await
            .map_err(|_| PanelError::Busy)
    }

    async fn command(&mut self, command: u8, data: &[u8]) -> Result<(), PanelError> {
        self.dc.set_low();
        self.cs.set_low();
        let mut result = self.spi.write(&[command]).await;
        if result.is_ok() && !data.is_empty() {
            self.dc.set_high();
            result = self.spi.write(data).await;
        }
        self.cs.set_high();
        result.map_err(|_| PanelError::Spi)
    }

    async fn setup(&mut self) -> Result<(), PanelError> {
        self.reset.set_low();
        Timer::after_millis(10).await;
        self.reset.set_high();
        Timer::after_millis(10).await;
        self.ready().await?;
        // 128 x 296, OTP waveform, B/W, shift right and scan down.
        self.command(0x00, &[0x97]).await?;
        self.command(0x01, &[0x03, 0x00, 0x2b, 0x2b, 0x2b]).await?;
        self.command(0x06, &[0x17; 3]).await?;
        self.command(0x03, &[0x00]).await?;
        self.command(0x41, &[0x00]).await?;
        self.command(0x60, &[0x22]).await?;
        // Pimoroni's inverted data interval setting interprets 1 as white.
        self.command(0x50, &[0x9c]).await?;
        self.command(0x30, &[0x3a]).await?;
        self.initialized = true;
        Ok(())
    }

    pub async fn update(&mut self, frame: &Frame, mode: Refresh) -> Result<(), PanelError> {
        let result = self.refresh(frame, mode).await;
        if result.is_err() {
            self.initialized = false;
            self.reset.set_low();
        }
        result
    }

    async fn refresh(&mut self, frame: &Frame, mode: Refresh) -> Result<(), PanelError> {
        if !self.initialized {
            self.setup().await?;
        }
        self.command(0x04, &[]).await?; // power on
        self.ready().await?;
        let (window, partial) = match mode {
            Refresh::Skip => unreachable!(),
            Refresh::Full => (
                Window {
                    x_start: 0,
                    x_end: WIDTH - 1,
                    y_start: 0,
                    y_end: HEIGHT - 1,
                },
                false,
            ),
            Refresh::Partial(window) => (window, true),
        };
        if partial {
            let start = (window.x_start as u16).to_be_bytes();
            let end = (window.x_end as u16).to_be_bytes();
            self.command(0x91, &[]).await?; // partial in
            self.command(
                0x90,
                &[
                    window.y_start as u8,
                    window.y_end as u8,
                    start[0],
                    start[1],
                    end[0],
                    end[1],
                    1,
                ],
            )
            .await?;
        } else {
            self.command(0x92, &[]).await?; // partial out
        }

        // Fill one DMA block at a time in controller scan order.
        self.command(0x13, &[]).await?; // data transmission 2
        let mut block = [0; 256];
        let first_bank = window.y_start / 8;
        let banks = window.y_end / 8 - first_bank + 1;
        let width = window.x_end - window.x_start + 1;
        for offset in (0..width * banks).step_by(block.len()) {
            let count = block.len().min(width * banks - offset);
            for (i, byte) in block[..count].iter_mut().enumerate() {
                let position = offset + i;
                *byte = frame.native_byte(
                    window.x_start + position / banks,
                    first_bank + position % banks,
                );
            }
            self.dc.set_high();
            self.cs.set_low();
            let result = self.spi.write(&block[..count]).await;
            self.cs.set_high();
            result.map_err(|_| PanelError::Spi)?;
        }
        self.command(0x11, &[]).await?; // data stop
        self.command(0x12, &[]).await?; // refresh
        self.ready().await?;
        if partial {
            self.command(0x92, &[]).await?;
        }
        self.command(0x02, &[]).await?; // power down the high-voltage supply
        self.ready().await
    }
}

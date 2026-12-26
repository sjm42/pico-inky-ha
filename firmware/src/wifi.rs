use cyw43::{JoinAuth, JoinOptions, NetDriver};
use embassy_net::{Config, DhcpConfig, Ipv4Cidr, Stack, StaticConfigV4};
use embassy_time::{Duration, Timer, with_timeout};

use crate::{config, diagnostics::RSSI};

pub fn net_config() -> Config {
    let wifi = &config::get().wifi;
    if let Ok(address) = wifi.address.parse() {
        Config::ipv4_static(StaticConfigV4 {
            address: Ipv4Cidr::new(address, wifi.prefix),
            gateway: wifi.gateway.parse().ok(),
            dns_servers: wifi
                .dns
                .iter()
                .map(|ip| ip.parse().expect("validated DNS address"))
                .collect(),
        })
    } else {
        let mut dhcp = DhcpConfig::default();
        dhcp.hostname = Some(wifi.hostname.clone());
        Config::dhcpv4(dhcp)
    }
}

#[embassy_executor::task]
pub async fn run_net(mut runner: embassy_net::Runner<'static, NetDriver<'static>>) -> ! {
    runner.run().await
}

#[embassy_executor::task]
pub async fn manage(mut control: cyw43::Control<'static>, stack: Stack<'static>) -> ! {
    let wifi = &config::get().wifi;
    let mut backoff = 1u64;
    loop {
        let options = if wifi.password.is_empty() {
            JoinOptions::new_open()
        } else {
            let mut options = JoinOptions::new(wifi.password.as_bytes());
            options.auth = JoinAuth::Wpa2;
            options
        };
        match with_timeout(
            Duration::from_secs(30),
            control.join(wifi.ssid.as_str(), options),
        )
        .await
        {
            Ok(Ok(())) => {
                if with_timeout(Duration::from_secs(40), async {
                    stack.wait_link_up().await;
                    stack.wait_config_up().await;
                })
                .await
                .is_ok()
                    && stack.is_link_up()
                {
                    backoff = 1;
                    defmt::info!("Wi-Fi has IPv4 configuration");
                    control.gpio_set(0, true).await;
                    while stack.is_link_up() && stack.is_config_up() {
                        let rssi = control.get_rssi().await;
                        RSSI.lock(|value| value.set(Some(rssi)));
                        Timer::after_secs(3).await;
                    }
                } else {
                    defmt::warn!("Wi-Fi link or IPv4 configuration timed out");
                }
            }
            Ok(Err(_)) => defmt::warn!("Wi-Fi association failed"),
            Err(_) => defmt::warn!("Wi-Fi association timed out"),
        }
        RSSI.lock(|value| value.set(None));
        control.gpio_set(0, false).await;
        control.leave().await;
        Timer::after_secs(backoff).await;
        backoff = (backoff * 2).min(60);
    }
}

#![no_std]
#![no_main]
#![deny(
    clippy::mem_forget,
    reason = "mem::forget is generally not safe to do with esp_hal types, especially those \
    holding buffers for the duration of a data transfer."
)]
#![deny(clippy::large_stack_frames)]

use embassy_executor::Spawner;
use embassy_net::StackResources;
use embassy_time::Timer;
use esp_backtrace as _;
use esp_hal::rmt::Rmt;
use esp_hal::timer::timg::TimerGroup;
use esp_hal::{clock::CpuClock, system::Stack, time::Rate};
use esp_hal_smartled::{RmtSmartLeds, WS2812B_TIMING, buffer_size, color_order};
use esp_radio::wifi::{ControllerConfig, Interface, WifiController, sta::StationConfig};
use esp_rtos::embassy::Executor;
use smart_leds_trait::RGB8;
use static_cell::{ConstStaticCell, StaticCell};

extern crate alloc;

mod led_task;
mod mdns;
mod rgb_server;

// This creates a default app-descriptor required by the esp-idf bootloader.
// For more information see: <https://docs.espressif.com/projects/esp-idf/en/stable/esp32/api-reference/system/app_image_format.html#application-description>
esp_bootloader_esp_idf::esp_app_desc!();

static RESOURCES: StaticCell<StackResources<4>> = StaticCell::new();
static LED_CORE_STACK: ConstStaticCell<Stack<{ 32 * 1024 }>> = ConstStaticCell::new(Stack::new());
static LED_EXECUTOR: StaticCell<Executor> = StaticCell::new();
const LED_COUNT: usize = 124;

type Strip = RmtSmartLeds<
    'static,
    { buffer_size::<RGB8>(LED_COUNT) },
    esp_hal::Async,
    RGB8,
    color_order::Grb,
>;

#[allow(
    clippy::large_stack_frames,
    reason = "it's not unusual to allocate larger buffers etc. in main"
)]
#[esp_rtos::main]
async fn main(spawner: Spawner) {
    // generator version: 2.0.0
    // generator parameters: -o esp32 -o unstable-hal -o alloc -o embassy -o wifi -o log -o esp-backtrace -o zed -o esp

    esp_println::logger::init_logger_from_env();

    let config = esp_hal::Config::default().with_cpu_clock(CpuClock::max());
    let peripherals = esp_hal::init(config);

    esp_alloc::heap_allocator!(#[esp_hal::ram(reclaimed)] size: 98768);

    let timg0 = TimerGroup::new(peripherals.TIMG0);
    esp_rtos::start(timg0.timer0, peripherals.FROM_CPU_INTR0);

    log::info!("Embassy initialized!");

    let wifi_config = esp_radio::wifi::Config::Station(
        StationConfig::default()
            .with_ssid("YOUR_WIFI_SSID".try_into().unwrap())
            .with_authentication(esp_radio::wifi::AuthenticationMethodConfig::Wpa2Personal(
                "YOUR_WIFI_PASSWORD".try_into().unwrap(),
            )),
    );

    let wifi_controller = WifiController::new(
        peripherals.WIFI,
        ControllerConfig::default().with_initial_config(wifi_config),
    )
    .unwrap();

    let device = Interface::station();
    let config = embassy_net::Config::dhcpv4(Default::default());
    let resources = RESOURCES.init(StackResources::new());

    let rng = esp_hal::rng::Rng::new();
    let seed = ((rng.random() as u64) << 32) | rng.random() as u64;

    let (stack, runner) = embassy_net::new(device, config, resources, seed);

    spawner.spawn(wifi_task(wifi_controller).unwrap());
    spawner.spawn(net_task(runner).unwrap());

    stack.wait_config_up().await;

    log::info!("IP configuration: {:?}", stack.config_v4());

    esp_rtos::start_second_core(
        peripherals.CPU_CTRL,
        peripherals.FROM_CPU_INTR1,
        LED_CORE_STACK.take(),
        move || {
            // into_async installs the RMT interrupt on the core that calls it.
            let frequency = Rate::from_mhz(80);
            let rmt = Rmt::new(peripherals.RMT, frequency).unwrap().into_async();

            // Four 64-symbol RMT blocks match the ESP-IDF configuration used with Wi-Fi.
            let strip = Strip::new_with_memsize(
                WS2812B_TIMING,
                rmt.channel0,
                peripherals.GPIO32,
                4,
                frequency,
            )
            .unwrap();

            LED_EXECUTOR.init(Executor::new()).run(|spawner| {
                spawner.spawn(led_task::run(strip).unwrap());
            });
        },
    );
    spawner.spawn(rgb_server::run(stack).unwrap());
    spawner.spawn(mdns::run(stack).unwrap());
}

#[embassy_executor::task]
async fn wifi_task(mut controller: WifiController<'static>) {
    loop {
        match controller.connect_async().await {
            Ok(info) => {
                log::info!("Wi-Fi connected: {:?}", info);

                let reason = controller.wait_for_disconnect_async().await;

                log::info!("Wi-Fi disconnected: {:?}", reason);
            }
            Err(err) => {
                log::error!("Connection failed: {:?}", err);
            }
        }

        Timer::after_secs(5).await;
    }
}

#[embassy_executor::task]
async fn net_task(mut runner: embassy_net::Runner<'static, Interface>) {
    runner.run().await;
}

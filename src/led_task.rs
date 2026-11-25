use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, signal::Signal};
use embassy_time::{Duration, Instant, Timer};
use smart_leds_trait::{RGB8, SmartLedsWriteAsync};

use super::{LED_COUNT, Strip};

const FRAME_INTERVAL: Duration = Duration::from_hz(120);
const FRAME_TIMEOUT: Duration = Duration::from_secs(5);
const COLOR_SMOOTHING_TIME: Duration = Duration::from_millis(70);
const BLACK: RGB8 = RGB8::new(0, 0, 0);

type Frame = [RGB8; LED_COUNT];

pub(super) static TARGET: Signal<CriticalSectionRawMutex, Frame> = Signal::new();

#[embassy_executor::task]
pub async fn run(mut strip: Strip) -> ! {
    let mut target = [BLACK; LED_COUNT];
    let mut smoothed = [[0.0_f32; 3]; LED_COUNT];
    let mut last_frame = None;
    let mut last_update = Instant::now();
    let mut next_update = last_update + FRAME_INTERVAL;

    loop {
        Timer::at(next_update).await;
        let now = Instant::now();
        let elapsed = now - last_update;
        last_update = now;
        next_update += FRAME_INTERVAL;
        if next_update <= now {
            next_update = now + FRAME_INTERVAL;
        }

        if let Some(frame) = TARGET.try_take() {
            target = frame;
            last_frame = Some(now);
        }
        let Some(received_at) = last_frame else {
            continue;
        };

        if now - received_at >= FRAME_TIMEOUT {
            match strip.write(core::iter::repeat_n(BLACK, LED_COUNT)).await {
                Ok(()) => {
                    last_frame = None;
                    smoothed.fill([0.0; 3]);
                }
                Err(err) => log::warn!("LED clear failed: {err:?}"),
            }
            continue;
        }

        let elapsed_ratio = elapsed.as_ticks() as f32 / COLOR_SMOOTHING_TIME.as_ticks() as f32;
        let alpha = 1.0 - libm::expf(-elapsed_ratio);
        for (current, target) in smoothed.iter_mut().zip(&target) {
            for (channel, value) in current.iter_mut().zip([target.r, target.g, target.b]) {
                *channel += alpha * (f32::from(value) - *channel);
            }
        }

        let pixels = smoothed.iter().map(|&[r, g, b]| {
            RGB8::new(
                libm::roundf(r) as u8,
                libm::roundf(g) as u8,
                libm::roundf(b) as u8,
            )
        });
        if let Err(err) = strip.write(pixels).await {
            log::warn!("LED write failed: {err:?}");
        }
    }
}

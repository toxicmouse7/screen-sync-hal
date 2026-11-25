use super::{LED_COUNT, led_task::TARGET};
use embassy_net::{
    Stack,
    udp::{PacketMetadata, UdpSocket},
};

#[embassy_executor::task]
pub async fn run(stack: Stack<'static>) -> ! {
    let mut rx_meta = [PacketMetadata::EMPTY; 4];
    let mut tx_meta = [PacketMetadata::EMPTY; 1];
    let mut rx_buffer = [0u8; 8192];
    let mut tx_buffer = [0u8; 512];

    let mut socket = UdpSocket::new(
        stack,
        &mut rx_meta,
        &mut rx_buffer,
        &mut tx_meta,
        &mut tx_buffer,
    );
    socket.bind(5000).expect("UDP bind failed");

    let mut packet = [0u8; 1472];
    loop {
        match socket.recv_from(&mut packet).await {
            Ok((len, _meta)) => {
                if len != LED_COUNT * 3 {
                    log::error!(
                        "UDP packet size mismatch. Expected: {}. Actual: {}.",
                        LED_COUNT * 3,
                        len
                    );

                    continue;
                }

                let (pixels, _) = packet[..len].as_chunks::<3>();
                TARGET.signal(core::array::from_fn(|i| pixels[i].into()));
            }
            Err(err) => log::warn!("UDP recv: {err:?}"),
        }
    }
}

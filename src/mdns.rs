use core::net::{Ipv4Addr, Ipv6Addr};

use edge_mdns::{
    HostAnswersMdnsHandler,
    buf::VecBufAccess,
    domain::base::Ttl,
    host::Host,
    io::{self, DEFAULT_SOCKET, Mdns},
};
use edge_nal::UdpSplit;
use edge_nal_embassy::{Udp, UdpBuffers};
use embassy_net::Stack;
use embassy_sync::{blocking_mutex::raw::NoopRawMutex, signal::Signal};
use esp_hal::rng::Rng;

#[embassy_executor::task]
pub async fn run(stack: Stack<'static>) {
    let ipv4 = stack
        .config_v4()
        .expect("DHCP must be ready")
        .address
        .address();
    let buffers = UdpBuffers::<1>::new();
    let udp = Udp::new(stack, &buffers);
    let interface = Some(Ipv4Addr::UNSPECIFIED);

    let mut socket = io::bind(&udp, DEFAULT_SOCKET, interface, None)
        .await
        .expect("mDNS bind failed");
    let (recv, send) = socket.split();

    let host = Host {
        hostname: "screen-sync",
        ipv4,
        ipv6: Ipv6Addr::UNSPECIFIED,
        ttl: Ttl::from_secs(60),
    };
    let changed = Signal::<NoopRawMutex, _>::new();
    let responder = Mdns::new(
        interface,
        None,
        recv,
        send,
        VecBufAccess::<NoopRawMutex, 1472>::new(),
        VecBufAccess::<NoopRawMutex, 1472>::new(),
        Rng::new(),
        &changed,
    );

    if let Err(err) = responder.run(HostAnswersMdnsHandler::new(&host)).await {
        log::warn!("mDNS responder failed: {err:?}");
    }
}

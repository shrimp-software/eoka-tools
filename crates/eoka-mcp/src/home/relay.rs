use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

const SOCKS: u8 = 5;
const NO_AUTH: u8 = 0;
const CONNECT: u8 = 1;
const GRANTED: u8 = 0;
const NOT_ALLOWED: u8 = 2;
const HOST_UNREACHABLE: u8 = 4;
const COMMAND_UNSUPPORTED: u8 = 7;
const ADDRESS_UNSUPPORTED: u8 = 8;

pub async fn serve(listener: TcpListener) {
    serve_where(listener, is_public).await;
}

async fn serve_where(listener: TcpListener, admits: fn(IpAddr) -> bool) {
    loop {
        if let Ok((client, _)) = listener.accept().await {
            tokio::spawn(async move {
                let _ = relay(client, admits).await;
            });
        }
    }
}

enum Target {
    Address(IpAddr),
    Name(String),
}

async fn relay(mut client: TcpStream, admits: fn(IpAddr) -> bool) -> io::Result<()> {
    let mut greeting = [0u8; 2];
    client.read_exact(&mut greeting).await?;
    if greeting[0] != SOCKS {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut methods = vec![0u8; usize::from(greeting[1])];
    client.read_exact(&mut methods).await?;
    client.write_all(&[SOCKS, NO_AUTH]).await?;

    let mut request = [0u8; 4];
    client.read_exact(&mut request).await?;
    if request[1] != CONNECT {
        return reply(&mut client, COMMAND_UNSUPPORTED).await;
    }
    let target = match request[3] {
        1 => {
            let mut octets = [0u8; 4];
            client.read_exact(&mut octets).await?;
            Target::Address(Ipv4Addr::from(octets).into())
        }
        3 => {
            let length = usize::from(client.read_u8().await?);
            let mut name = vec![0u8; length];
            client.read_exact(&mut name).await?;
            match String::from_utf8(name) {
                Ok(name) => Target::Name(name),
                Err(_) => return reply(&mut client, ADDRESS_UNSUPPORTED).await,
            }
        }
        4 => {
            let mut octets = [0u8; 16];
            client.read_exact(&mut octets).await?;
            Target::Address(Ipv6Addr::from(octets).into())
        }
        _ => return reply(&mut client, ADDRESS_UNSUPPORTED).await,
    };
    let port = client.read_u16().await?;

    let addresses = admitted_addresses(target, port, admits).await;
    if addresses.is_empty() {
        return reply(&mut client, NOT_ALLOWED).await;
    }
    let Some(mut upstream) = connect_first(&addresses).await else {
        return reply(&mut client, HOST_UNREACHABLE).await;
    };
    reply(&mut client, GRANTED).await?;
    tokio::io::copy_bidirectional(&mut client, &mut upstream).await?;
    Ok(())
}

async fn reply(client: &mut TcpStream, code: u8) -> io::Result<()> {
    client
        .write_all(&[SOCKS, code, 0, 1, 0, 0, 0, 0, 0, 0])
        .await
}

async fn admitted_addresses(
    target: Target,
    port: u16,
    admits: fn(IpAddr) -> bool,
) -> Vec<SocketAddr> {
    let resolved: Vec<SocketAddr> = match target {
        Target::Address(address) => vec![SocketAddr::new(address, port)],
        Target::Name(name) => tokio::net::lookup_host((name.as_str(), port))
            .await
            .map(Iterator::collect)
            .unwrap_or_default(),
    };
    if resolved.iter().all(|address| admits(address.ip())) {
        resolved
    } else {
        Vec::new()
    }
}

async fn connect_first(addresses: &[SocketAddr]) -> Option<TcpStream> {
    for address in addresses {
        if let Ok(stream) = TcpStream::connect(address).await {
            return Some(stream);
        }
    }
    None
}

pub fn is_public(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(address) => is_public_v4(address),
        IpAddr::V6(address) => {
            if let Some(mapped) = address.to_ipv4_mapped().or_else(|| embedded_v4(address)) {
                return is_public_v4(mapped);
            }
            let first = address.segments()[0];
            !(address.is_loopback()
                || address.is_unspecified()
                || address.is_multicast()
                || first & 0xfe00 == 0xfc00
                || first & 0xffc0 == 0xfe80)
        }
    }
}

fn embedded_v4(address: Ipv6Addr) -> Option<Ipv4Addr> {
    let segments = address.segments();
    let nat64 = segments[..6] == [0x64, 0xff9b, 0, 0, 0, 0];
    let compatible = segments[..6] == [0, 0, 0, 0, 0, 0] && segments[6] != 0;
    let [.., a, b, c, d] = address.octets();
    if nat64 || compatible {
        return Some(Ipv4Addr::new(a, b, c, d));
    }
    (segments[0] == 0x2002).then(|| {
        let [_, _, a, b, c, d, ..] = address.octets();
        Ipv4Addr::new(a, b, c, d)
    })
}

fn is_public_v4(address: Ipv4Addr) -> bool {
    let [first, second, third, _] = address.octets();
    !(address.is_private()
        || address.is_loopback()
        || address.is_link_local()
        || address.is_broadcast()
        || address.is_multicast()
        || address.is_unspecified()
        || address.is_documentation()
        || first == 0
        || first >= 240
        || (first == 100 && second & 0xc0 == 64)
        || (first == 198 && second & 0xfe == 18)
        || (first == 192 && second == 0 && third == 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_network_addresses_are_refused() {
        for address in [
            "127.0.0.1",
            "10.0.0.5",
            "172.16.4.1",
            "192.168.1.1",
            "169.254.169.254",
            "100.64.0.1",
            "100.100.100.100",
            "0.0.0.0",
            "224.0.0.251",
            "255.255.255.255",
            "::1",
            "::",
            "fe80::1",
            "fd7a:115c:a1e0::1",
            "::ffff:192.168.1.1",
            "::192.168.1.1",
            "64:ff9b::a00:1",
            "2002:c0a8:101::1",
            "ff02::fb",
        ] {
            let parsed: IpAddr = address.parse().unwrap();
            assert!(!is_public(parsed), "{address} must be refused");
        }
    }

    #[test]
    fn internet_addresses_are_allowed() {
        for address in [
            "1.1.1.1",
            "93.184.216.34",
            "100.63.255.255",
            "100.128.0.1",
            "2606:4700:4700::1111",
            "::ffff:8.8.8.8",
            "2002:808:808::1",
        ] {
            let parsed: IpAddr = address.parse().unwrap();
            assert!(is_public(parsed), "{address} must be allowed");
        }
    }

    async fn ask(target: &[u8]) -> u8 {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(serve(listener));
        let mut client = TcpStream::connect(address).await.unwrap();
        client.write_all(&[SOCKS, 1, NO_AUTH]).await.unwrap();
        let mut chosen = [0u8; 2];
        client.read_exact(&mut chosen).await.unwrap();
        assert_eq!(chosen, [SOCKS, NO_AUTH]);
        client.write_all(target).await.unwrap();
        let mut answer = [0u8; 10];
        client.read_exact(&mut answer).await.unwrap();
        answer[1]
    }

    #[tokio::test]
    async fn a_request_for_this_machine_is_refused_by_address_and_by_name() {
        let service = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let [high, low] = service.local_addr().unwrap().port().to_be_bytes();
        let by_address = [SOCKS, CONNECT, 0, 1, 127, 0, 0, 1, high, low];
        assert_eq!(ask(&by_address).await, NOT_ALLOWED);
        let mut by_name = vec![SOCKS, CONNECT, 0, 3, 9];
        by_name.extend_from_slice(b"localhost");
        by_name.extend_from_slice(&[high, low]);
        assert_eq!(ask(&by_name).await, NOT_ALLOWED);
    }

    #[tokio::test]
    async fn an_admitted_connection_carries_bytes_both_ways() {
        let service = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let [high, low] = service.local_addr().unwrap().port().to_be_bytes();
        tokio::spawn(async move {
            let (mut stream, _) = service.accept().await.unwrap();
            let mut heard = [0u8; 4];
            stream.read_exact(&mut heard).await.unwrap();
            assert_eq!(&heard, b"ping");
            stream.write_all(b"pong").await.unwrap();
        });
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(serve_where(listener, |_| true));
        let mut client = TcpStream::connect(address).await.unwrap();
        client.write_all(&[SOCKS, 1, NO_AUTH]).await.unwrap();
        let mut chosen = [0u8; 2];
        client.read_exact(&mut chosen).await.unwrap();
        let mut request = vec![SOCKS, CONNECT, 0, 3, 9];
        request.extend_from_slice(b"localhost");
        request.extend_from_slice(&[high, low]);
        client.write_all(&request).await.unwrap();
        let mut answer = [0u8; 10];
        client.read_exact(&mut answer).await.unwrap();
        assert_eq!(answer[1], GRANTED);
        client.write_all(b"ping").await.unwrap();
        let mut heard = [0u8; 4];
        client.read_exact(&mut heard).await.unwrap();
        assert_eq!(&heard, b"pong");
    }

    #[tokio::test]
    async fn only_connect_is_served() {
        assert_eq!(
            ask(&[SOCKS, 3, 0, 1, 1, 1, 1, 1, 0, 53]).await,
            COMMAND_UNSUPPORTED
        );
    }
}

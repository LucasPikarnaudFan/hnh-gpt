// SPDX-License-Identifier: GPL-3.0-or-later
// Private sidecar for the HNH C22 application. Ephemeral identity, no address publisher.
// Each C22 TLS exchange has its own bidirectional stream. Only the local C22
// protocol may reach the bounded loopback listener belonging to this invitation.
use iroh::{
    Endpoint, EndpointAddr, EndpointId, RelayMode, RelayUrl,
    endpoint::{Connection, presets},
};
use serde::Deserialize;
use serde_json::json;
use std::{
    io::{self, BufRead, Read, Write},
    net::Ipv4Addr,
    sync::Arc,
    time::Duration,
};
use tokio::{
    io::AsyncWriteExt,
    net::{TcpListener, TcpStream},
    sync::{Semaphore, oneshot},
    time::timeout,
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
const ALPN: &[u8] = b"hnh-c22-private/1";
const LOCAL: Ipv4Addr = Ipv4Addr::LOCALHOST;
const DIAL: Duration = Duration::from_secs(12);

#[derive(Deserialize)]
#[serde(tag = "action", deny_unknown_fields)]
enum Role {
    #[serde(rename = "hote")]
    Host { port: u16 },
    #[serde(rename = "invite")]
    Guest { id: String, relay: String },
}

fn authorized_relay(name: &str) -> Result<RelayUrl> {
    if name.len() > 96 || !name.is_ascii() {
        return Err("relay".into());
    }
    let url: RelayUrl = name.parse()?;
    if !RelayMode::Default.relay_map().contains(&url) || url.to_string() != name {
        return Err("relay".into());
    }
    Ok(url)
}
fn parse(input: &str) -> Result<Role> {
    if input.len() > 512 {
        return Err("size".into());
    }
    let command = serde_json::from_str::<Role>(input)?;
    match &command {
        Role::Host { port } if *port < 1024 => return Err("local".into()),
        Role::Guest { id, relay } => {
            if id.len() != 64 || !id.bytes().all(|c| c.is_ascii_hexdigit()) {
                return Err("id".into());
            }
            let _: EndpointId = id.parse()?;
            authorized_relay(relay)?;
        }
        _ => {}
    }
    Ok(command)
}
fn output(value: serde_json::Value) -> Result<()> {
    let mut pipe = io::stdout().lock();
    writeln!(pipe, "{value}")?;
    pipe.flush()?;
    Ok(())
}
async fn endpoint(host: bool) -> Result<Endpoint> {
    let builder = Endpoint::builder(presets::Minimal).clear_address_lookup();
    let builder = if host {
        builder.alpns(vec![ALPN.to_vec()])
    } else {
        builder
    };
    #[cfg(feature = "loopback-bench")]
    let builder = builder
        .clear_ip_transports()
        .relay_mode(RelayMode::Disabled)
        .bind_addr((LOCAL, if host { 44573u16 } else { 0u16 }))?;
    #[cfg(not(feature = "loopback-bench"))]
    let builder = builder.relay_mode(RelayMode::Default);
    let ep = builder.bind().await?;
    #[cfg(not(feature = "loopback-bench"))]
    timeout(Duration::from_secs(15), ep.online()).await?;
    Ok(ep)
}
async fn application_stream(
    mut tx: iroh::endpoint::SendStream,
    mut rx: iroh::endpoint::RecvStream,
    port: u16,
) -> Result<()> {
    // Reject anything except a bounded first TLS record for a C22 handshake.
    let mut header = [0u8; 5];
    timeout(Duration::from_secs(3), rx.read_exact(&mut header)).await??;
    let size = u16::from_be_bytes([header[3], header[4]]) as usize;
    if header[0] != 22 || header[1] != 3 || !(64..=16384).contains(&size) {
        return Err("protocol".into());
    }
    let mut first = vec![0u8; size];
    timeout(Duration::from_secs(3), rx.read_exact(&mut first)).await??;
    if first[0] != 1
        || !first
            .windows(12)
            .any(|s| s == b"hnh-c22-duo/" || s == b"hnh-c22-pair")
        || !first.windows(12).any(|s| s == b"hnh-p1.local")
    {
        return Err("application".into());
    }
    let mut tcp = TcpStream::connect((LOCAL, port)).await?;
    tcp.set_nodelay(true)?;
    tcp.write_all(&header).await?;
    tcp.write_all(&first).await?;
    let mut quic = tokio::io::join(&mut rx, &mut tx);
    tokio::io::copy_bidirectional(&mut tcp, &mut quic).await?;
    Ok(())
}
async fn receive(conn: Connection, port: u16, limit: Arc<Semaphore>) -> Result<()> {
    loop {
        let (send, recv) = conn.accept_bi().await?;
        let Ok(permit) = limit.clone().try_acquire_owned() else {
            continue;
        };
        tokio::spawn(async move {
            let _guard = permit;
            let _ = application_stream(send, recv, port).await;
        });
    }
}
async fn host(ep: &Endpoint, port: u16) -> Result<()> {
    #[cfg(feature = "loopback-bench")]
    let relay = "https://euc1-1.relay.n0.iroh.link./".parse::<RelayUrl>()?;
    #[cfg(not(feature = "loopback-bench"))]
    let relay = ep.addr().relay_urls().next().cloned().ok_or("no relay")?;
    authorized_relay(&relay.to_string())?;
    output(json!({"event":"pret","id":ep.id().to_string(),"relay":relay.to_string()}))?;
    let peers = Arc::new(Semaphore::new(4));
    let streams = Arc::new(Semaphore::new(6));
    while let Some(incoming) = ep.accept().await {
        let Ok(permit) = peers.clone().try_acquire_owned() else {
            incoming.refuse();
            continue;
        };
        let slots = streams.clone();
        tokio::spawn(async move {
            let _guard = permit;
            if let Ok(Ok(conn)) = timeout(DIAL, async { incoming.await }).await {
                let _ = receive(conn, port, slots).await;
            }
        });
    }
    Err("end".into())
}
async fn guest(ep: &Endpoint, id: &str, name: &str) -> Result<()> {
    let addr = EndpointAddr::new(id.parse()?);
    #[cfg(feature = "loopback-bench")]
    let target = {
        authorized_relay(name)?;
        addr.with_ip_addr((LOCAL, 44573).into())
    };
    #[cfg(not(feature = "loopback-bench"))]
    let target = addr.with_relay_url(authorized_relay(name)?);
    let mut conn = timeout(DIAL, ep.connect(target.clone(), ALPN)).await??;
    let socket = TcpListener::bind((LOCAL, 0)).await?;
    output(json!({"event":"pret","port":socket.local_addr()?.port()}))?;
    let streams = Arc::new(Semaphore::new(5));
    loop {
        let (mut client, _) = socket.accept().await?;
        client.set_nodelay(true)?;
        let Ok(permit) = streams.clone().try_acquire_owned() else {
            continue;
        };
        if conn.close_reason().is_some() {
            let Ok(Ok(next)) = timeout(DIAL, ep.connect(target.clone(), ALPN)).await else {
                continue;
            };
            conn = next;
        }
        let current = conn.clone();
        tokio::spawn(async move {
            let _guard = permit;
            if let Ok(Ok((send, recv))) = timeout(DIAL, current.open_bi()).await {
                let mut stream = tokio::io::join(recv, send);
                let _ = tokio::io::copy_bidirectional(&mut client, &mut stream).await;
            }
        });
    }
}
async fn run(role: Role) -> Result<()> {
    let ep = endpoint(matches!(role, Role::Host { .. })).await?;
    match role {
        Role::Host { port } => host(&ep, port).await,
        Role::Guest { id, relay } => guest(&ep, &id, &relay).await,
    }
}
#[tokio::main(flavor = "multi_thread", worker_threads = 2)]
async fn main() {
    let (begin, start) = oneshot::channel();
    let (finish, stop) = oneshot::channel();
    std::thread::spawn(move || {
        let mut pipe = io::stdin().lock();
        let mut line = String::new();
        if pipe.by_ref().take(513).read_line(&mut line).is_ok() && line.ends_with('\n') {
            let _ = begin.send(line);
            let mut closed = [0u8; 1];
            let _ = pipe.read(&mut closed);
        }
        let _ = finish.send(());
    });
    let outcome = tokio::select! {
        biased;
        _=stop=>Ok(()),
        result=async{
            let raw=timeout(Duration::from_secs(8),start).await??;
            run(parse(&raw)?).await
        }=>result
    };
    if outcome.is_err() {
        let _ = output(json!({"event":"erreur"}));
        std::process::exit(1);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn limited_input() {
        for s in [
            r#"{"action":"hote","port":80}"#,
            r#"{"action":"hote","port":0}"#,
            r#"{"action":"hote","port":1234,"host":"invalid"}"#,
            r#"{"action":"invite","id":"","relay":""}"#,
        ] {
            assert!(parse(s).is_err());
        }
        assert!(parse(r#"{"action":"hote","port":54321}"#).is_ok());
    }
    #[test]
    fn only_canonical_default_relays() {
        let urls = RelayMode::Default.relay_map().urls::<Vec<_>>();
        assert!(!urls.is_empty());
        for x in urls {
            assert!(authorized_relay(&x.to_string()).is_ok());
        }
        for bad in [
            "https://localhost/",
            "https://euc1-1.relay.n0.iroh.link./other",
            "file:///tmp",
            "https://user@euc1-1.relay.n0.iroh.link./",
        ] {
            assert!(authorized_relay(bad).is_err());
        }
    }
}

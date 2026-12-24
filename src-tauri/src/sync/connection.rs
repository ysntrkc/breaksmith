//! Keeps a WebSocket to the sync server open and connects again whenever it is lost.

use futures_util::{SinkExt, StreamExt};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::{lookup_host, TcpStream};
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender};
use tokio::time::{sleep, sleep_until, timeout, Instant};
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::{Error, Message};
use tokio_tungstenite::{client_async, WebSocketStream};

const FIRST_WAIT: Duration = Duration::from_secs(2);
const LONGEST_WAIT: Duration = Duration::from_secs(60);
const PING_EVERY: Duration = Duration::from_secs(30);
const ANSWER_TIME: Duration = Duration::from_secs(10);
/// The server closes with this when the code was replaced.
const REPLACED: u16 = 4410;

#[derive(Debug, Clone, PartialEq)]
pub enum Report {
    Open,
    Text(String),
    /// The connection is lost or could not be made. It is tried again.
    Offline,
    /// The server does not know this code. That ends the connection.
    Unknown,
    /// The code was replaced by another one. That ends the connection.
    Replaced,
}

pub struct Target {
    /// Such as wss://sync.example.com
    pub server: String,
    pub room: String,
    pub password: String,
    pub device: String,
    /// Makes the room if the server does not know it.
    pub create: bool,
}

enum Order {
    Send(String),
    /// The computer was asleep, so the connection may be dead.
    Check,
}

/// Dropping it closes the connection.
pub struct Connection {
    orders: UnboundedSender<Order>,
}

impl Connection {
    pub fn open(target: Target, report: impl Fn(Report) + Send + Sync + 'static) -> Self {
        let (orders, receiver) = unbounded_channel();
        tauri::async_runtime::spawn(keep_open(target, receiver, report));
        Self { orders }
    }

    pub fn send(&self, text: String) {
        let _ = self.orders.send(Order::Send(text));
    }

    pub fn check(&self) {
        let _ = self.orders.send(Order::Check);
    }
}

trait Stream: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Stream for T {}
type Socket = WebSocketStream<Box<dyn Stream>>;

enum End {
    Lost(String),
    Unknown,
    Replaced,
    /// Nobody wants the connection any more.
    Dropped,
}

async fn keep_open(mut target: Target, mut orders: UnboundedReceiver<Order>, report: impl Fn(Report) + Send + Sync) {
    let mut wait = FIRST_WAIT;
    loop {
        let end = match timeout(ANSWER_TIME * 3, connect(&target)).await {
            Err(_) => End::Lost("no answer".into()),
            Ok(Err(end)) => end,
            Ok(Ok(socket)) => {
                target.create = false;
                wait = FIRST_WAIT;
                // What was meant for the last connection is of no use to this one.
                while let Ok(Order::Send(_) | Order::Check) = orders.try_recv() {}
                crate::info!("sync: connected");
                report(Report::Open);
                talk(socket, &mut orders, &report).await
            }
        };
        match end {
            End::Lost(reason) => {
                crate::info!("sync: no connection, trying again in {} s ({reason})", wait.as_secs());
                report(Report::Offline);
            }
            End::Unknown => return report(Report::Unknown),
            End::Replaced => return report(Report::Replaced),
            End::Dropped => return,
        }
        let until = Instant::now() + wait;
        wait = (wait * 2).min(LONGEST_WAIT);
        loop {
            tokio::select! {
                _ = sleep_until(until) => break,
                order = orders.recv() => match order {
                    None => return,
                    Some(Order::Check) => {
                        // The network needs a moment after the computer wakes up.
                        sleep(Duration::from_secs(1)).await;
                        wait = FIRST_WAIT;
                        break;
                    }
                    Some(Order::Send(_)) => {}
                },
            }
        }
    }
}

fn lost(error: impl std::fmt::Display) -> End {
    End::Lost(error.to_string())
}

async fn connect(target: &Target) -> Result<Socket, End> {
    let create = if target.create { "&create=1" } else { "" };
    let url = format!("{}/v1/{}?device={}{create}", target.server.trim_end_matches('/'), target.room, target.device);
    let mut request = url.into_client_request().map_err(lost)?;
    let password = target.password.parse().map_err(lost)?;
    request.headers_mut().insert("Authorization", password);

    let is_encrypted = request.uri().scheme_str() == Some("wss");
    let host = request.uri().host().unwrap_or_default().to_string();
    let port = request.uri().port_u16().unwrap_or(if is_encrypted { 443 } else { 80 });
    let stream = reach(host.trim_matches(['[', ']']), port).await?;
    let stream: Box<dyn Stream> = if is_encrypted { Box::new(encrypt(&host, stream).await?) } else { Box::new(stream) };
    match client_async(request, stream).await {
        Ok((socket, _)) => Ok(socket),
        Err(Error::Http(response)) if response.status() == 404 => Err(End::Unknown),
        Err(Error::Http(response)) if response.status() == 410 => Err(End::Replaced),
        Err(error) => Err(lost(error)),
    }
}

/// Tries every address, because on some networks those of IPv6 lead nowhere.
async fn reach(host: &str, port: u16) -> Result<TcpStream, End> {
    let mut end = lost("no address");
    for address in lookup_host((host, port)).await.map_err(lost)? {
        match timeout(ANSWER_TIME / 2, TcpStream::connect(address)).await {
            Ok(Ok(stream)) => {
                let _ = stream.set_nodelay(true);
                return Ok(stream);
            }
            Ok(Err(error)) => end = lost(error),
            Err(_) => end = lost("no answer"),
        }
    }
    Err(end)
}

/// Trusts whom the operating system trusts. The updater brings the same library for encryption along,
/// and what passes here is encrypted with the sync code anyway.
#[allow(deprecated)]
async fn encrypt(host: &str, stream: TcpStream) -> Result<impl Stream, End> {
    use rustls_platform_verifier::BuilderVerifierExt;
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .and_then(|builder| builder.with_platform_verifier())
        .map_err(lost)?
        .with_no_client_auth();
    let name = rustls::pki_types::ServerName::try_from(host.to_string()).map_err(lost)?;
    tokio_rustls::TlsConnector::from(Arc::new(config)).connect(name, stream).await.map_err(lost)
}

async fn talk(mut socket: Socket, orders: &mut UnboundedReceiver<Order>, report: &(impl Fn(Report) + Send + Sync)) -> End {
    let mut next_ping = Instant::now() + PING_EVERY;
    let mut answer_by: Option<Instant> = None;
    loop {
        let out_of_time = async {
            match answer_by {
                Some(time) => sleep_until(time).await,
                None => std::future::pending().await,
            }
        };
        let text = tokio::select! {
            message = socket.next() => {
                match message {
                    Some(Ok(Message::Text(text))) if text.as_str() == "pong" => {}
                    Some(Ok(Message::Text(text))) => report(Report::Text(text.to_string())),
                    Some(Ok(Message::Close(Some(frame)))) if u16::from(frame.code) == REPLACED => return End::Replaced,
                    Some(Ok(Message::Close(_))) | None => return lost("closed by the server"),
                    Some(Ok(_)) => {}
                    Some(Err(error)) => return lost(error),
                }
                answer_by = None;
                continue;
            }
            order = orders.recv() => match order {
                Some(Order::Send(text)) => text,
                Some(Order::Check) => {
                    next_ping = Instant::now();
                    continue;
                }
                None => {
                    let _ = timeout(Duration::from_secs(1), socket.close(None)).await;
                    return End::Dropped;
                }
            },
            _ = sleep_until(next_ping) => {
                next_ping = Instant::now() + PING_EVERY;
                answer_by = answer_by.or(Some(Instant::now() + ANSWER_TIME));
                "ping".to_string()
            }
            _ = out_of_time => return lost("no answer"),
        };
        match timeout(ANSWER_TIME, socket.send(Message::text(text))).await {
            Ok(Ok(())) => {}
            Ok(Err(error)) => return lost(error),
            Err(_) => return lost("could not send"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Needs the internet, so only `cargo test -- --ignored` runs it.
    #[test]
    #[ignore]
    fn reaches_the_real_server() {
        let name = crate::sync::code::new_name;
        let target =
            Target { server: crate::sync::SERVER.into(), room: name(), password: name(), device: name(), create: false };
        let (sender, reports) = std::sync::mpsc::channel();
        let _connection = Connection::open(target, move |report| {
            let _ = sender.send(report);
        });
        // It is there and says that it does not know this code.
        let mut report = reports.recv_timeout(Duration::from_secs(60)).unwrap();
        if report == Report::Offline {
            report = reports.recv_timeout(Duration::from_secs(60)).unwrap();
        }
        assert_eq!(report, Report::Unknown);
    }
}

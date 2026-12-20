//! Local daemon IPC protocol (Unix domain socket on Unix; loopback TCP on Windows).

use std::io::{BufRead, BufReader, Write};
use std::path::Path;

use serde::{Deserialize, Serialize};

/// Requests sent from desktop GUI or CLI to the Aether daemon.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum IpcRequest {
    Ping,
    Status,
    ApplyProfile(u8),
    RestoreFans,
    Shutdown,
}

/// Responses returned by the Aether daemon.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum IpcResponse {
    Pong,
    Status {
        version: String,
        active_profile: u8,
        watchdog_tripped: bool,
    },
    Ok,
    Error(String),
}

/// Encode a single line-delimited JSON IPC message.
pub fn encode_line<T: Serialize>(msg: &T) -> Result<String, String> {
    let mut s = serde_json::to_string(msg).map_err(|e| format!("ipc encode error: {e}"))?;
    s.push('\n');
    Ok(s)
}

/// Handle one request line on a stream using the provided handler closure.
pub fn handle_stream<S: std::io::Read + std::io::Write>(
    mut stream: S,
    handler: &mut dyn FnMut(IpcRequest) -> IpcResponse,
) -> std::io::Result<()> {
    let mut line = String::new();
    let mut reader = BufReader::new(&mut stream);
    let bytes = reader.read_line(&mut line)?;
    if bytes == 0 {
        return Ok(());
    }
    let resp = match serde_json::from_str::<IpcRequest>(&line) {
        Ok(req) => handler(req),
        Err(e) => IpcResponse::Error(format!("invalid IPC request: {e}")),
    };
    let encoded = encode_line(&resp).unwrap_or_else(|e| format!("{{\"Error\":\"{e}\"}}\n"));
    drop(reader);
    stream.write_all(encoded.as_bytes())?;
    stream.flush()
}

/// Run a single-request local IPC round-trip on Unix (`UnixListener`/`UnixStream`).
#[cfg(unix)]
pub fn serve_once_unix(
    socket_path: &Path,
    mut handler: impl FnMut(IpcRequest) -> IpcResponse,
) -> std::io::Result<()> {
    use std::os::unix::net::UnixListener;
    let _ = std::fs::remove_file(socket_path);
    let listener = UnixListener::bind(socket_path)?;
    let (stream, _) = listener.accept()?;
    let res = handle_stream(stream, &mut handler);
    let _ = std::fs::remove_file(socket_path);
    res
}

/// Send one IPC request over a Unix domain socket and decode the response.
#[cfg(unix)]
pub fn send_unix(socket_path: &Path, req: &IpcRequest) -> Result<IpcResponse, String> {
    use std::os::unix::net::UnixStream;
    let mut stream =
        UnixStream::connect(socket_path).map_err(|e| format!("ipc connect failed: {e}"))?;
    let line = encode_line(req)?;
    stream
        .write_all(line.as_bytes())
        .map_err(|e| format!("ipc write failed: {e}"))?;
    stream.flush().map_err(|e| e.to_string())?;
    let mut resp_line = String::new();
    BufReader::new(stream)
        .read_line(&mut resp_line)
        .map_err(|e| format!("ipc read failed: {e}"))?;
    serde_json::from_str(&resp_line).map_err(|e| format!("ipc decode failed: {e}"))
}

/// Run a persistent local IPC server on Unix until `IpcRequest::Shutdown` is received.
#[cfg(unix)]
pub fn serve_loop_unix(
    socket_path: &Path,
    mut handler: impl FnMut(IpcRequest) -> IpcResponse,
) -> std::io::Result<()> {
    use std::os::unix::net::UnixListener;
    let _ = std::fs::remove_file(socket_path);
    let listener = UnixListener::bind(socket_path)?;
    for incoming in listener.incoming() {
        let stream = incoming?;
        let mut should_stop = false;
        handle_stream(stream, &mut |req| {
            if req == IpcRequest::Shutdown {
                should_stop = true;
            }
            handler(req)
        })?;
        if should_stop {
            break;
        }
    }
    let _ = std::fs::remove_file(socket_path);
    Ok(())
}

/// Loopback-only (`127.0.0.1:0`) single-request IPC server for Windows.
#[cfg(not(unix))]
pub fn serve_once_loopback(
    addr_file: &Path,
    mut handler: impl FnMut(IpcRequest) -> IpcResponse,
) -> std::io::Result<()> {
    use std::net::TcpListener;
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let addr = listener.local_addr()?;
    std::fs::write(addr_file, addr.to_string())?;
    let (stream, _) = listener.accept()?;
    let res = handle_stream(stream, &mut handler);
    let _ = std::fs::remove_file(addr_file);
    res
}

/// Persistent loopback-only IPC server on Windows until `IpcRequest::Shutdown` is received.
#[cfg(not(unix))]
pub fn serve_loop_loopback(
    addr_file: &Path,
    mut handler: impl FnMut(IpcRequest) -> IpcResponse,
) -> std::io::Result<()> {
    use std::net::TcpListener;
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let addr = listener.local_addr()?;
    std::fs::write(addr_file, addr.to_string())?;
    for incoming in listener.incoming() {
        let stream = incoming?;
        let mut should_stop = false;
        handle_stream(stream, &mut |req| {
            if req == IpcRequest::Shutdown {
                should_stop = true;
            }
            handler(req)
        })?;
        if should_stop {
            break;
        }
    }
    let _ = std::fs::remove_file(addr_file);
    Ok(())
}

/// Send one IPC request over Windows loopback TCP using the port written in `addr_file`.
#[cfg(not(unix))]
pub fn send_loopback(addr_file: &Path, req: &IpcRequest) -> Result<IpcResponse, String> {
    use std::net::TcpStream;
    let addr = std::fs::read_to_string(addr_file).map_err(|e| format!("addr read failed: {e}"))?;
    let mut stream =
        TcpStream::connect(addr.trim()).map_err(|e| format!("ipc connect failed: {e}"))?;
    let line = encode_line(req)?;
    stream
        .write_all(line.as_bytes())
        .map_err(|e| format!("ipc write failed: {e}"))?;
    stream.flush().map_err(|e| e.to_string())?;
    let mut resp_line = String::new();
    BufReader::new(stream)
        .read_line(&mut resp_line)
        .map_err(|e| format!("ipc read failed: {e}"))?;
    serde_json::from_str(&resp_line).map_err(|e| format!("ipc decode failed: {e}"))
}

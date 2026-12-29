//! Loopback control-channel client used to trigger app state dump/restore.

use std::env;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

pub fn send_x5_cmd(cmd: &str) -> Result<String, String> {
    let port: u16 = env::var("X5_CTL_PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .filter(|&p| p > 0)
        .ok_or_else(|| "X5 control channel unavailable".to_string())?;
    let token = env::var("X5_CTL_TOKEN").unwrap_or_default();
    let addr = format!("127.0.0.1:{}", port)
        .parse()
        .map_err(|e| format!("control address: {}", e))?;
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(1200))
        .map_err(|e| format!("control connect: {}", e))?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(6000)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(1200)));
    let line = format!("{}\t{}\n", token, cmd);
    stream
        .write_all(line.as_bytes())
        .map_err(|e| format!("control write: {}", e))?;
    let mut resp = String::new();
    let _ = stream.read_to_string(&mut resp);
    let resp = resp.trim().to_string();
    if resp.starts_with("err:") {
        Err(resp)
    } else {
        Ok(resp)
    }
}

pub fn notify_refresh() {
    let _ = send_x5_cmd("backup-refresh");
}

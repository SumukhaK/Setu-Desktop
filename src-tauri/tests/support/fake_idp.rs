//! TEST ONLY: a tiny OIDC provider + org token service for the DT-14 manual
//! check. It mints Setu JWTs with `genadb-testidp`; it is never shipped.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    let mut listen = "127.0.0.1:9100".to_owned();
    let mut dir = PathBuf::from(".");
    let mut subject = "alice".to_owned();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut index = 0;
    while index + 1 < args.len() {
        match args[index].as_str() {
            "--listen" => listen = args[index + 1].clone(),
            "--dir" => dir = PathBuf::from(&args[index + 1]),
            "--sub" => subject = args[index + 1].clone(),
            other => {
                eprintln!("fake-idp: unknown flag {other}");
                std::process::exit(2);
            }
        }
        index += 2;
    }
    let listener = TcpListener::bind(&listen).expect("bind fake-idp");
    println!(
        "fake-idp listening on http://{} (subject {subject})",
        listener.local_addr().expect("addr")
    );
    for stream in listener.incoming() {
        let Ok(stream) = stream else { break };
        let dir = dir.clone();
        let subject = subject.clone();
        std::thread::spawn(move || {
            let _ = serve(stream, &dir, &subject);
        });
    }
}

fn serve(mut stream: TcpStream, dir: &Path, subject: &str) -> std::io::Result<()> {
    let Some((method, target, body)) = read_request(&mut stream) else {
        return Ok(());
    };
    let path = target.split('?').next().unwrap_or("");
    let query = target.split_once('?').map_or("", |(_, query)| query);
    match (method.as_str(), path) {
        ("GET", "/authorize") => {
            let state = query_value(query, "state").unwrap_or_default();
            let redirect = query_value(query, "redirect_uri").unwrap_or_default();
            let location = format!("{redirect}?code=fixture-code&state={state}");
            respond(&mut stream, "302 Found", "", &[("Location", &location)])
        }
        ("POST", "/token") => {
            let tokens = format!(
                r#"{{"id_token":"{}","access_token":"fixture-access","refresh_token":"fixture-refresh"}}"#,
                id_token(subject)
            );
            respond(&mut stream, "200 OK", &tokens, &[])
        }
        ("POST", "/v1/identity") => {
            let public_key = serde_json::from_str::<serde_json::Value>(&body)
                .ok()
                .and_then(|value| value["public_key"].as_str().map(str::to_owned))
                .unwrap_or_default();
            let output = Command::new(testidp_path())
                .args([
                    "issue",
                    "--dir",
                    &dir.to_string_lossy(),
                    "--sub",
                    subject,
                    "--typ",
                    "user",
                    "--key",
                    &public_key,
                    "--ttl",
                    "600",
                ])
                .output();
            match output {
                Ok(output) if output.status.success() => {
                    let token = String::from_utf8_lossy(&output.stdout).trim().to_owned();
                    respond(
                        &mut stream,
                        "200 OK",
                        &format!(r#"{{"token":"{token}"}}"#),
                        &[],
                    )
                }
                _ => respond(&mut stream, "500 Internal Server Error", "", &[]),
            }
        }
        _ => respond(&mut stream, "404 Not Found", "", &[]),
    }
}

fn testidp_path() -> PathBuf {
    if let Some(path) = std::env::var_os("GENADB_TESTIDP") {
        return PathBuf::from(path);
    }
    let name = if cfg!(windows) {
        "genadb-testidp.exe"
    } else {
        "genadb-testidp"
    };
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|parent| parent.join(name)))
        .unwrap_or_else(|| PathBuf::from(name))
}

fn read_request(stream: &mut TcpStream) -> Option<(String, String, String)> {
    let mut bytes = Vec::new();
    let mut buffer = [0u8; 2048];
    loop {
        let read = stream.read(&mut buffer).ok()?;
        if read == 0 {
            return None;
        }
        bytes.extend_from_slice(&buffer[..read]);
        if let Some(end) = bytes
            .windows(4)
            .position(|window| window == b"\r\n\r\n")
            .map(|index| index + 4)
        {
            let head = String::from_utf8_lossy(&bytes[..end]).into_owned();
            let length = head
                .lines()
                .find_map(|line| {
                    let (name, value) = line.split_once(':')?;
                    name.eq_ignore_ascii_case("content-length")
                        .then(|| value.trim().parse::<usize>().ok())
                        .flatten()
                })
                .unwrap_or(0);
            while bytes.len() < end + length {
                let read = stream.read(&mut buffer).ok()?;
                if read == 0 {
                    break;
                }
                bytes.extend_from_slice(&buffer[..read]);
            }
            let mut parts = head.lines().next()?.split_whitespace();
            let method = parts.next()?.to_owned();
            let target = parts.next()?.to_owned();
            return Some((
                method,
                target,
                String::from_utf8_lossy(&bytes[end..]).into_owned(),
            ));
        }
    }
}

fn respond(
    stream: &mut TcpStream,
    status: &str,
    body: &str,
    headers: &[(&str, &str)],
) -> std::io::Result<()> {
    let mut extra = String::new();
    for (name, value) in headers {
        extra.push_str(&format!("{name}: {value}\r\n"));
    }
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(response.as_bytes())?;
    stream.flush()
}

fn query_value(query: &str, key: &str) -> Option<String> {
    query.split('&').find_map(|pair| {
        let (name, value) = pair.split_once('=')?;
        (name == key).then(|| percent_decode(value))
    })
}

fn percent_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[index + 1..index + 3]).unwrap_or("");
            if let Ok(byte) = u8::from_str_radix(hex, 16) {
                out.push(byte);
                index += 3;
                continue;
            }
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn id_token(subject: &str) -> String {
    let header = base64url(b"{}");
    let payload = base64url(format!(r#"{{"sub":"{subject}"}}"#).as_bytes());
    format!("{header}.{payload}.fixture")
}

fn base64url(bytes: &[u8]) -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            chunk.get(1).copied().unwrap_or(0),
            chunk.get(2).copied().unwrap_or(0),
        ];
        let value = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        let chars = match chunk.len() {
            1 => 2,
            2 => 3,
            _ => 4,
        };
        for index in 0..chars {
            let shift = 18 - index * 6;
            out.push(ALPHABET[((value >> shift) & 0x3f) as usize] as char);
        }
    }
    out
}

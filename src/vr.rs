//! Local stereo frame transport for Quest Browser. ADB reverse exposes this
//! loopback-only server to the headset without opening a LAN port.
use glam::{Mat4, Quat, Vec3};
use serde_json::Value;
use std::{
    io::{self, BufRead, BufReader, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    path::Path,
    process::Command,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender},
    },
    thread,
    time::{Duration, Instant},
};

pub const PORT: u16 = 8765;
pub const EYE_SIZE: i32 = 768;
const PAGE: &str = include_str!("quest.html");
const OVERSCAN: f32 = 0.82;

#[derive(Clone, Copy)]
pub struct Eye {
    pub offset: Vec3,
    pub rotation: Quat,
    optics: [f32; 4],
}
impl Eye {
    pub fn projection(self) -> Mat4 {
        let mut projection = Mat4::perspective_rh_gl(95f32.to_radians(), 1., 0.055, 4600.);
        projection.x_axis.x = self.optics[0] * OVERSCAN;
        projection.y_axis.y = self.optics[1] * OVERSCAN;
        projection.z_axis.x = self.optics[2] * OVERSCAN;
        projection.z_axis.y = self.optics[3] * OVERSCAN;
        projection
    }
}

pub struct Request {
    pub eyes: [Eye; 2],
    pub pixels: SyncSender<Vec<u8>>,
    queued: Instant,
}

pub struct Bridge {
    inbox: Receiver<Request>,
    running: Arc<AtomicBool>,
    last_frame: Option<Instant>,
}
impl Bridge {
    pub fn start() -> io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, PORT))?;
        listener.set_nonblocking(true)?;
        let (producer, inbox) = mpsc::sync_channel(1);
        let running = Arc::new(AtomicBool::new(true));
        let running_server = running.clone();
        thread::Builder::new()
            .name("quest-usb".into())
            .spawn(move || {
                while running_server.load(Ordering::Acquire) {
                    match listener.accept() {
                        Ok((mut socket, _)) => {
                            let _ = client(&mut socket, &producer);
                        }
                        Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(2));
                        }
                        Err(_) => break,
                    }
                }
            })?;
        let usb_running = running.clone();
        let _ = thread::Builder::new()
            .name("quest-adb".into())
            .spawn(move || {
                usb_setup(usb_running);
            });
        Ok(Self {
            inbox,
            running,
            last_frame: None,
        })
    }
    pub fn frame(&mut self) -> Option<Request> {
        let request = self.inbox.try_recv().ok()?;
        if request.queued.elapsed() > Duration::from_millis(450) {
            return None;
        }
        self.last_frame = Some(Instant::now());
        Some(request)
    }
    pub fn streaming(&self) -> bool {
        self.last_frame
            .is_some_and(|last| last.elapsed() < Duration::from_millis(260))
    }
}

fn usb_setup(running: Arc<AtomicBool>) {
    // Apps opened from Finder often lack Homebrew's directories in PATH.
    let executable = ["/opt/homebrew/bin/adb", "/usr/local/bin/adb"]
        .into_iter()
        .find(|p| Path::new(*p).is_file())
        .unwrap_or("adb");
    let adb = |args: &[&str]| Command::new(executable).arg("-d").args(args).output();
    let port = format!("tcp:{PORT}");
    let url = format!("http://127.0.0.1:{PORT}/");
    let mut linked = false;
    while running.load(Ordering::Acquire) {
        let Ok(state) = adb(&["get-state"]) else {
            return;
        };
        if !state.status.success() || String::from_utf8_lossy(&state.stdout).trim() != "device" {
            linked = false;
        } else if !linked
            && let Ok(model) = adb(&["shell", "getprop", "ro.product.model"])
            && String::from_utf8_lossy(&model.stdout)
                .to_ascii_lowercase()
                .contains("quest")
            && running.load(Ordering::Acquire)
            && adb(&["reverse", &port, &port]).is_ok_and(|out| out.status.success())
        {
            linked = true;
            let _ = adb(&[
                "shell",
                "am",
                "start",
                "-a",
                "android.intent.action.VIEW",
                "-d",
                &url,
                "-p",
                "com.oculus.browser",
            ]);
            eprintln!("Quest USB connected: open {url} in Quest Browser");
        }
        thread::sleep(Duration::from_millis(1500));
    }
}
impl Drop for Bridge {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Release);
    }
}

fn floats<const N: usize>(value: &Value) -> Option<[f32; N]> {
    let values = value.as_array()?;
    if values.len() != N {
        return None;
    }
    let mut out = [0.; N];
    for (i, v) in values.iter().enumerate() {
        out[i] = v.as_f64()? as f32;
        if !out[i].is_finite() {
            return None;
        }
    }
    Some(out)
}

fn eye(value: &Value) -> Option<Eye> {
    let mut offset = Vec3::from_array(floats(&value["p"])?);
    let rotation = Quat::from_array(floats(&value["q"])?);
    let optics = floats::<4>(&value["f"])?;
    if !(0.75..=1.25).contains(&rotation.length_squared())
        || offset.abs().max_element() > 3.
        || !optics[..2].iter().all(|m| (0.35..=3.5).contains(m))
        || !optics[2..].iter().all(|m| m.abs() < 1.)
    {
        return None;
    }
    offset = offset.clamp(Vec3::new(-0.75, -0.55, -0.75), Vec3::new(0.75, 0.7, 0.55));
    Some(Eye {
        offset,
        rotation: rotation.normalize(),
        optics,
    })
}

fn reply(socket: &mut TcpStream, status: &str, mime: &str, content: &[u8]) -> io::Result<()> {
    write!(
        socket,
        "HTTP/1.1 {status}\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n",
        content.len()
    )?;
    socket.write_all(content)
}

fn loopback_host(host: &str) -> bool {
    host == format!("127.0.0.1:{PORT}") || host == format!("localhost:{PORT}")
}

fn client(socket: &mut TcpStream, producer: &SyncSender<Request>) -> io::Result<()> {
    socket.set_read_timeout(Some(Duration::from_millis(350)))?;
    socket.set_write_timeout(Some(Duration::from_millis(500)))?;
    socket.set_nodelay(true)?;
    // Keep both the header and pose body bounded. Only same-origin JSON
    // requests can render a frame; the server never accepts game controls.
    let mut reader = BufReader::new(&mut *socket).take(8192);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    let mut request = line.split_whitespace();
    let (method, path) = (
        request.next().unwrap_or("").to_owned(),
        request.next().unwrap_or("").to_owned(),
    );
    let mut host = false;
    let mut origin = true;
    let mut json = false;
    let mut length = 0;
    loop {
        line.clear();
        if reader.read_line(&mut line)? == 0 || line.trim().is_empty() {
            break;
        }
        if let Some((name, value)) = line.trim().split_once(':') {
            let value = value.trim();
            match name.to_ascii_lowercase().as_str() {
                "host" => host = loopback_host(value),
                "origin" => origin = value.strip_prefix("http://").is_some_and(loopback_host),
                "content-type" => json = value == "application/json",
                "content-length" => length = value.parse().unwrap_or(0),
                _ => {}
            }
        }
    }
    if !host || !origin {
        return reply(
            socket,
            "403 Forbidden",
            "text/plain",
            b"Local VR client only",
        );
    }
    if method == "GET" && path == "/" {
        return reply(
            socket,
            "200 OK",
            "text/html; charset=utf-8",
            PAGE.as_bytes(),
        );
    }
    if method != "POST" || path != "/frame" {
        return reply(socket, "404 Not Found", "text/plain", b"");
    }
    if !json || !(2..=2048).contains(&length) {
        return reply(socket, "400 Bad Request", "text/plain", b"Invalid pose");
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    let eyes = serde_json::from_slice::<Value>(&body)
        .ok()
        .and_then(|body| Some([eye(&body[0])?, eye(&body[1])?]));
    let Some(eyes) = eyes else {
        return reply(
            socket,
            "400 Bad Request",
            "text/plain",
            b"Invalid stereo pose",
        );
    };
    let (pixels, result) = mpsc::sync_channel(1);
    let job = Request {
        eyes,
        pixels,
        queued: Instant::now(),
    };
    let frame = if producer.try_send(job).is_ok() {
        result.recv_timeout(Duration::from_millis(550)).ok()
    } else {
        None
    };
    let Some(frame) = frame else {
        return reply(
            socket,
            "503 Service Unavailable",
            "text/plain",
            b"Waiting for game",
        );
    };
    #[cfg(target_os = "macos")]
    if let Some(jpeg) = crate::vr_jpeg::encode(&frame, (2 * EYE_SIZE) as usize, EYE_SIZE as usize) {
        return reply(socket, "200 OK", "image/jpeg", &jpeg);
    }
    let rgb: Vec<_> = frame
        .chunks_exact(4)
        .flat_map(|px| px[..3].iter().copied())
        .collect();
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 77)
        .encode(
            &rgb,
            (2 * EYE_SIZE) as u32,
            EYE_SIZE as u32,
            image::ExtendedColorType::Rgb8,
        )
        .map_err(io::Error::other)?;
    reply(socket, "200 OK", "image/jpeg", &jpeg)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn asymmetric_xr_projection_keeps_eye_offsets_and_overscan() {
        let right_eye = eye(&json!({
            "p": [0.032, 0.06, -0.08], "q": [0., 0., 0., 1.],
            "f": [1.12, 1.21, -0.17, 0.09]
        }))
        .unwrap();
        assert_eq!(right_eye.offset, Vec3::new(0.032, 0.06, -0.08));
        let center = right_eye.projection().project_point3(Vec3::NEG_Z);
        assert!((center.x - 0.17 * OVERSCAN).abs() < 1e-5);
        assert!((center.y + 0.09 * OVERSCAN).abs() < 1e-5);
        assert!(eye(&json!({"p":[0,0,0], "q":[0,0,0,0], "f":[1,1,0,0]})).is_none());
        assert!(eye(&json!({"p":[4,0,0], "q":[0,0,0,1], "f":[1,1,0,0]})).is_none());
    }
}

//! Optional Linux/Xwayland software presentation. This tiny local client is
//! built when the eframe graphics stack isn't in the offline Cargo cache.
//! No TCP transport. The renderer and all app widgets are shared with Windows.
#![cfg(all(target_os = "linux", not(feature = "native")))]
use crate::{
    study::Study,
    ui::{App, probe::Software},
};
use anyhow::{Context as _, Result, bail, ensure};
use egui::*;
use std::io::{ErrorKind, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::{Duration, Instant};
fn u16at(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}
fn u32at(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes(b[i..i + 4].try_into().unwrap())
}
fn short(n: u16) -> Vec<u8> {
    n.to_le_bytes().to_vec()
}
fn words(ns: &[u32]) -> Vec<u8> {
    ns.iter().flat_map(|x| x.to_le_bytes()).collect()
}
fn padded(src: &[u8]) -> Vec<u8> {
    let mut a = src.to_vec();
    a.resize(src.len().next_multiple_of(4), 0);
    a
}
fn request(cmd: u8, op: u8, parts: &[&[u8]]) -> Vec<u8> {
    let mut out = vec![cmd, op, 0, 0];
    for p in parts {
        out.extend(*p)
    }
    let len = (out.len() / 4) as u16;
    out[2..4].copy_from_slice(&len.to_le_bytes());
    out
}
// Read only the current local display's authentication record, as Xlib does.
// It is used for session setup only and never sent to any other endpoint.
fn local_auth(display: &str) -> Option<Vec<u8>> {
    let path = std::env::var_os("XAUTHORITY")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|v| PathBuf::from(v).join(".Xauthority")))?;
    let mut f = std::fs::File::open(path).ok()?;
    if f.metadata().ok()?.len() > 1024 * 1024 {
        return None;
    }
    let mut bytes = Vec::new();
    f.read_to_end(&mut bytes).ok()?;
    let mut pos = 0;
    let next = |pos: &mut usize| -> Option<&[u8]> {
        let size = u16::from_be_bytes(bytes.get(*pos..*pos + 2)?.try_into().ok()?) as usize;
        *pos += 2;
        let rec = bytes.get(*pos..*pos + size)?;
        *pos += size;
        Some(rec)
    };
    while pos + 2 <= bytes.len() {
        let family = u16::from_be_bytes(bytes[pos..pos + 2].try_into().ok()?);
        pos += 2;
        let _name = next(&mut pos)?;
        let number = next(&mut pos)?;
        let protocol = next(&mut pos)?;
        let data = next(&mut pos)?;
        if matches!(family, 256 | 65535)
            && number == display.as_bytes()
            && protocol == b"MIT-MAGIC-COOKIE-1"
            && data.len() == 16
        {
            return Some(data.to_vec());
        }
    }
    None
}
fn reply(stream: &mut UnixStream) -> Result<Vec<u8>> {
    loop {
        let mut q = vec![0u8; 32];
        stream.read_exact(&mut q)?;
        ensure!(q[0] != 0, "X11 · Error {} / {}", q[1], q[10]);
        if q[0] == 1 {
            let len = u32at(&q, 4) as usize * 4;
            ensure!(len <= 1_048_576, "X11 · Reply");
            q.resize(32 + len, 0);
            stream.read_exact(&mut q[32..])?;
            return Ok(q);
        }
    }
}
fn atom(stream: &mut UnixStream, name: &str) -> Result<u32> {
    stream.write_all(&request(
        16,
        0,
        &[&short(name.len() as u16), &[0, 0], &padded(name.as_bytes())],
    ))?;
    Ok(u32at(&reply(stream)?, 8))
}
struct Window {
    socket: UnixStream,
    id: u32,
    gc: u32,
    protocols: u32,
    delete: u32,
    depth: u8,
    limit: usize,
    keys: Vec<Vec<u32>>,
    w: usize,
    h: usize,
    queue: Vec<u8>,
}
impl Window {
    fn create() -> Result<Self> {
        let name = std::env::var("DISPLAY").context("DISPLAY · X11 / Xwayland")?;
        let display = name
            .strip_prefix(':')
            .and_then(|v| v.split('.').next())
            .context("Lokales DISPLAY / DISPLAY locale")?;
        let d = display.parse::<u16>()?;
        let mut socket =
            UnixStream::connect(format!("/tmp/.X11-unix/X{d}")).context("X11 / Xwayland")?;
        socket.set_read_timeout(Some(Duration::from_secs(8)))?;
        let data = local_auth(display).unwrap_or_default();
        let method = if data.is_empty() {
            &b""[..]
        } else {
            &b"MIT-MAGIC-COOKIE-1"[..]
        };
        socket.write_all(&[
            b'l',
            0,
            11,
            0,
            0,
            0,
            method.len() as u8,
            0,
            data.len() as u8,
            0,
            0,
            0,
        ])?;
        socket.write_all(&padded(method))?;
        socket.write_all(&padded(&data))?;
        let mut hdr = [0u8; 8];
        socket.read_exact(&mut hdr)?;
        ensure!(
            hdr[0] == 1,
            "X11 · Sitzung nicht verfügbar / Sessione non disponibile"
        );
        let mut info = vec![0u8; u16at(&hdr, 6) as usize * 4];
        socket.read_exact(&mut info)?;
        ensure!(
            info.len() >= 32 && info[20] > 0 && info[22] == 0,
            "X11 · Setup"
        );
        let base = u32at(&info, 4);
        let mask = u32at(&info, 8);
        let limit = u16at(&info, 18) as usize * 4;
        let start = 32 + (u16at(&info, 16) as usize).next_multiple_of(4);
        let pos = start + 8 * info[21] as usize;
        ensure!(
            info.len() >= pos + 40 && mask & 3 == 3 && limit > 16384,
            "X11 · Screen"
        );
        let root = u32at(&info, pos);
        let depth = info[pos + 38];
        ensure!(
            depth == 24
                && info[start..pos]
                    .chunks_exact(8)
                    .any(|p| p[0] == depth && p[1] == 32),
            "X11 · TrueColor 24/32"
        );
        let w = (u16at(&info, pos + 20) as usize)
            .saturating_sub(30)
            .clamp(660, 1440);
        let h = (u16at(&info, pos + 22) as usize)
            .saturating_sub(86)
            .clamp(540, 900);
        let id = base | 1;
        let gc = base | 2;
        let protocols = atom(&mut socket, "WM_PROTOCOLS")?;
        let delete = atom(&mut socket, "WM_DELETE_WINDOW")?;
        let net = atom(&mut socket, "_NET_WM_NAME")?;
        let utf = atom(&mut socket, "UTF8_STRING")?;
        let first = info[26];
        let count = info[27].saturating_sub(first).saturating_add(1);
        socket.write_all(&request(101, 0, &[&[first, count, 0, 0]]))?;
        let kb = reply(&mut socket)?;
        let k = kb[1] as usize;
        let mut keys = vec![vec![]; 256];
        ensure!(
            k > 0 && kb.len() >= 32 + k * count as usize * 4,
            "X11 · Keymap"
        );
        for j in 0..count as usize {
            keys[first as usize + j] = (0..k).map(|i| u32at(&kb, 32 + 4 * (j * k + i))).collect()
        }
        let events = 1u32 | 2 | 4 | 8 | 16 | 32 | 64 | (1 << 15) | (1 << 17) | (1 << 21);
        socket.write_all(&request(
            1,
            0,
            &[&words(&[
                id,
                root,
                0,
                w as u32 | ((h as u32) << 16),
                1 << 16,
                0,
                (1 << 1) | (1 << 11),
                0xffffff,
                events,
            ])],
        ))?;
        let title = b"KIONOV.buildingphysics";
        for (property, kind, v) in [
            (39u32, 31u32, &title[..]),
            (net, utf, &title[..]),
            (
                67,
                31,
                &b"kionov-buildingphysics\0KIONOV.buildingphysics\0"[..],
            ),
        ] {
            socket.write_all(&request(
                18,
                0,
                &[&words(&[id, property, kind, 8, v.len() as u32]), &padded(v)],
            ))?;
        }
        socket.write_all(&request(
            18,
            0,
            &[&words(&[id, protocols, 4, 32, 1, delete])],
        ))?;
        let mut hints = vec![0u32; 18];
        hints[0] = 1 << 4;
        hints[5] = 660;
        hints[6] = 540;
        socket.write_all(&request(
            18,
            0,
            &[&words(&[id, 40, 41, 32, 18]), &words(&hints)],
        ))?;
        socket.write_all(&request(55, 0, &[&words(&[gc, id, 0])]))?;
        socket.write_all(&request(8, 0, &[&words(&[id])]))?;
        socket.flush()?;
        Ok(Self {
            socket,
            id,
            gc,
            protocols,
            delete,
            depth,
            limit,
            keys,
            w,
            h,
            queue: Vec::new(),
        })
    }
    fn present(&mut self, buf: &[u8]) -> Result<()> {
        let pitch = self.w * 4;
        let chunk = (self.limit - 24) / pitch;
        ensure!(chunk > 0, "X11 · Width");
        for (i, stripe) in buf.chunks(chunk * pitch).enumerate() {
            let y = i * chunk;
            let lines = stripe.len() / pitch;
            let mut req = vec![72u8, 2];
            req.extend(short((6 + stripe.len() / 4) as u16));
            req.extend(words(&[
                self.id,
                self.gc,
                self.w as u32 | ((lines as u32) << 16),
                (y as u32) << 16,
                (self.depth as u32) << 8,
            ]));
            req.reserve(stripe.len());
            for px in stripe.chunks_exact(4) {
                req.extend([px[2], px[1], px[0], 0])
            }
            self.socket.write_all(&req)?;
        }
        self.socket.flush()?;
        Ok(())
    }
    fn read(&mut self, wait: Duration) -> Result<Vec<[u8; 32]>> {
        self.socket
            .set_read_timeout(Some(wait.max(Duration::from_millis(1))))?;
        let mut buf = [0; 8192];
        match self.socket.read(&mut buf) {
            Ok(0) => bail!("X11 · Verbindung beendet / Connessione terminata"),
            Ok(n) => self.queue.extend(&buf[..n]),
            Err(e)
                if matches!(
                    e.kind(),
                    ErrorKind::TimedOut | ErrorKind::WouldBlock | ErrorKind::Interrupted
                ) => {}
            Err(e) => return Err(e.into()),
        }
        let mut result = Vec::new();
        let mut offset = 0;
        while self.queue.len() - offset >= 32 {
            let q: &[u8; 32] = self.queue[offset..offset + 32].try_into().unwrap();
            ensure!(q[0] != 0, "X11 · Error {}, opcode {}", q[1], q[10]);
            let extra = if matches!(q[0] & 127, 1 | 35) {
                4 * u32at(q, 4) as usize
            } else {
                0
            };
            ensure!(extra < 8_388_608, "X11 · Size");
            if self.queue.len() - offset < 32 + extra {
                break;
            }
            result.push(*q);
            offset += 32 + extra;
        }
        self.queue.drain(..offset);
        Ok(result)
    }
}

fn keyboard(sym: u32) -> Option<Key> {
    Some(match sym {
        0xff08 => Key::Backspace,
        0xff09 | 0xfe20 => Key::Tab,
        0xff0d | 0xff8d => Key::Enter,
        0xff1b => Key::Escape,
        0xff50 => Key::Home,
        0xff51 => Key::ArrowLeft,
        0xff52 => Key::ArrowUp,
        0xff53 => Key::ArrowRight,
        0xff54 => Key::ArrowDown,
        0xff55 => Key::PageUp,
        0xff56 => Key::PageDown,
        0xff57 => Key::End,
        0xff63 => Key::Insert,
        0xffff => Key::Delete,
        0xffbe => Key::F1,
        32 => Key::Space,
        0xffb0..=0xffb9 => Key::from_name(&(sym - 0xffb0).to_string())?,
        0x20..=0x7e => Key::from_name(&char::from_u32(sym)?.to_ascii_uppercase().to_string())?,
        _ => return None,
    })
}
fn modifiers(state: u16) -> Modifiers {
    Modifiers {
        alt: state & 8 != 0,
        ctrl: state & 4 != 0,
        shift: state & 1 != 0,
        command: state & 4 != 0,
        mac_cmd: false,
    }
}
pub fn run(study: Study, file: Option<PathBuf>, capture: Option<PathBuf>, view: Option<crate::entry::ReturnView>) -> Result<()> {
    let mut window = Window::create()?;
    let ctx = Context::default();
    let mut app = App::for_start(&ctx, study, file, view);
    let mut sw = Software::default();
    let start = Instant::now();
    let mut redraw = Instant::now();
    let mut focus = true;
    let mut mods = Modifiers::default();
    let mut count = 0;
    let mut clipboard = String::new();
    loop {
        let batch = window.read(
            redraw
                .saturating_duration_since(Instant::now())
                .min(Duration::from_millis(150)),
        )?;
        let mut events = Vec::new();
        let mut repaint = Instant::now() >= redraw;
        for b in batch {
            let cmd = b[0] & 127;
            let state = u16at(&b, 28);
            let pos = pos2(u16at(&b, 24) as i16 as f32, u16at(&b, 26) as i16 as f32);
            match cmd {
                2 | 3 => {
                    mods = modifiers(state);
                    let keys = &window.keys[b[1] as usize];
                    if keys.is_empty() {
                        continue;
                    }
                    let base = keys[0];
                    let upper = keys.get(1).copied().unwrap_or_default();
                    let mut sym = if mods.shift && upper != 0 {
                        upper
                    } else {
                        base
                    };
                    if state & 128 != 0 && keys.len() >= 4 {
                        let alt = keys[2 + usize::from(mods.shift)];
                        if alt != 0 {
                            sym = alt
                        }
                    }
                    if state & 2 != 0 && matches!(sym,65..=90|97..=122) {
                        sym ^= 32
                    }
                    if let Some(key) = keyboard(sym) {
                        if cmd == 2 && mods.command {
                            match key {
                                Key::V => events.push(Event::Paste(clipboard.clone())),
                                Key::C => events.push(Event::Copy),
                                Key::X => events.push(Event::Cut),
                                _ => {}
                            }
                        }
                        events.push(Event::Key {
                            key,
                            physical_key: keyboard(base),
                            pressed: cmd == 2,
                            repeat: false,
                            modifiers: mods,
                        });
                    }
                    if cmd == 2 && !mods.ctrl && !mods.alt {
                        let token = match sym {
                            0x20..=0x7e | 0xa0..=0xff => Some(sym),
                            0xffb0..=0xffb9 => Some(48 + sym - 0xffb0),
                            0xffae => Some(46),
                            0xffad => Some(45),
                            0x20ac => Some(sym),
                            0x01000000..=0x0110ffff => Some(sym & 0xffffff),
                            _ => None,
                        };
                        if let Some(c) = token.and_then(char::from_u32) {
                            events.push(Event::Text(c.to_string()))
                        }
                    }
                    repaint = true
                }
                4 | 5 => {
                    mods = modifiers(state);
                    if b[1] >= 4 {
                        if cmd == 4 {
                            events.push(Event::MouseWheel {
                                unit: MouseWheelUnit::Point,
                                delta: match b[1] {
                                    4 => vec2(0., 41.),
                                    5 => vec2(0., -41.),
                                    6 => vec2(41., 0.),
                                    _ => vec2(-41., 0.),
                                },
                                modifiers: mods,
                            })
                        }
                    } else {
                        events.push(Event::PointerMoved(pos));
                        events.push(Event::PointerButton {
                            pos,
                            button: match b[1] {
                                2 => PointerButton::Middle,
                                3 => PointerButton::Secondary,
                                _ => PointerButton::Primary,
                            },
                            pressed: cmd == 4,
                            modifiers: mods,
                        })
                    }
                    repaint = true
                }
                6 | 7 => {
                    mods = modifiers(state);
                    events.push(Event::PointerMoved(pos));
                    repaint = true
                }
                8 => {
                    events.push(Event::PointerGone);
                    repaint = true
                }
                9 | 10 => {
                    focus = cmd == 9;
                    events.push(Event::WindowFocused(focus));
                    repaint = true
                }
                12 | 19 => repaint = true,
                17 => return Ok(()),
                22 => {
                    let w = u16at(&b, 20) as usize;
                    let h = u16at(&b, 22) as usize;
                    if (1..=8192).contains(&w) && (1..=8192).contains(&h) && w * h <= 24_000_000 {
                        window.w = w;
                        window.h = h;
                        repaint = true
                    }
                }
                33 if u32at(&b, 8) == window.protocols && u32at(&b, 12) == window.delete => {
                    if app.can_quit() {
                        return Ok(());
                    }
                    app.ask_close();
                    repaint = true
                }
                _ => {}
            }
        }
        if !repaint {
            continue;
        }
        let size = vec2(window.w as f32, window.h as f32);
        let zoom = (size.x / 660.).min(size.y / 540.).min(1.0);
        ctx.set_zoom_factor(zoom);
        if zoom < 1. {
            for e in &mut events {
                match e {
                    Event::PointerMoved(p) | Event::PointerButton { pos: p, .. } => *p = *p / zoom,
                    _ => {}
                }
            }
        }
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size / zoom)),
            time: Some(start.elapsed().as_secs_f64()),
            events,
            modifiers: mods,
            focused: focus,
            ..Default::default()
        };
        let out = ctx.run(input, |ctx| app.paint(ctx));
        if app.exit_requested() {
            return Ok(());
        }
        for cmd in &out.platform_output.commands {
            if let OutputCommand::CopyText(t) = cmd {
                clipboard = t.clone()
            }
        }
        let delay = out
            .viewport_output
            .get(&ViewportId::ROOT)
            .map_or(Duration::from_secs(2), |o| o.repaint_delay);
        if capture.is_some() && count>=4 && app.waiting_for_static(){
            sw.render(&ctx,out,window.w,window.h,false);
            redraw=Instant::now()+Duration::from_millis(170);
            continue;
        }
        if capture.is_some()&&count==5{app.check_static_frame(&out)?;}
        let pixels = sw.render(&ctx, out, window.w, window.h, true);
        window.present(&pixels)?;
        count += 1;
        if let Some(path) = &capture {
            if count >= 6 {
                crate::ui::probe::png_file(
                    path.parent().unwrap_or_else(|| std::path::Path::new(".")),
                    path.file_name().unwrap().to_str().context("png")?,
                    window.w,
                    window.h,
                    &pixels,
                )?;
                return Ok(());
            }
        }
        redraw = Instant::now()
            + if count < 4 || capture.is_some() || app.computing() {
                Duration::from_millis(30)
            } else {
                delay.clamp(Duration::from_millis(12), Duration::from_secs(8))
            };
    }
}

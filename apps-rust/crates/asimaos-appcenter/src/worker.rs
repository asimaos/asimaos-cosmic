//! Runs one change's steps on a worker thread: commands with their output turned into progress,
//! downloads with checksums, snapd changes, system units and small file actions. Cancel kills the
//! running program's process group.

use crate::devtools;
use crate::net;
use crate::snapd;
use crate::types::{Action, CatCfg, Ev, JobPlan, Step};
use serde_json::Value;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::time::{Duration, Instant};

pub fn alternative(url: &str, cats: &[CatCfg]) -> Option<String> {
    for c in cats {
        if c.added.is_empty() {
            continue;
        }
        if let Some(rest) = url.strip_prefix(&c.added) {
            if c.first {
                return Some(format!("{}{rest}", c.shipped));
            }
            return None;
        }
        if let Some(rest) = url.strip_prefix(&c.shipped) {
            return Some(format!("{}{rest}", c.added));
        }
    }
    None
}

fn overall(steps: usize, index: usize, within: Option<i32>) -> i32 {
    if steps == 0 || (steps == 1 && within.is_none()) {
        return -1;
    }
    let w = within.unwrap_or(0).clamp(0, 100) as f64 / 100.0;
    (100.0 * ((index.min(steps) as f64) + w) / steps as f64).clamp(0.0, 100.0) as i32
}

fn parse_flatpak(line: &str) -> Option<(String, i32)> {
    // "Installing 2/3… ▍  45%  1.2 MB/s"
    let pct_pos = line.rfind('%')?;
    let before = line[..pct_pos].trim_end();
    let digits: String = before
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_digit())
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    if digits.is_empty() {
        return None;
    }
    let p: i32 = digits.parse().ok()?;
    if p > 100 {
        return None;
    }
    let head = before[..before.len() - digits.len()].trim_end();
    // Find the last "N/M" pair in the head.
    let tokens: Vec<&str> = head.split_whitespace().collect();
    let mut part = 0;
    let mut parts = 0;
    let mut text = head.to_string();
    for (i, tok) in tokens.iter().enumerate() {
        let clean: String = tok
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '/')
            .collect();
        if let Some((a, b)) = clean.split_once('/') {
            if let (Ok(a), Ok(b)) = (a.parse::<i32>(), b.parse::<i32>()) {
                part = a;
                parts = b;
                text = tokens[..=i].join(" ");
                break;
            }
        }
    }
    if parts <= 0 || part < 1 || part > parts {
        return None;
    }
    let within = (100.0 * ((part - 1) as f64 + p as f64 / 100.0) / parts as f64) as i32;
    // The words before the progress bar (drop the bar glyph part).
    let cut = text.split('…').next().unwrap_or(&text);
    Some((format!("{}…", cut.trim_end_matches(' ')), within))
}

fn kill_group(child: &mut Child, sig: i32) {
    let pid = child.id() as i32;
    unsafe {
        libc::kill(-pid, sig);
    }
}

#[allow(clippy::too_many_arguments)]
fn run_cmd(
    program: &str,
    args: &[String],
    flatpak: bool,
    title: &str,
    step_index: usize,
    step_count: usize,
    tx: &Sender<Ev>,
    cancel: &AtomicBool,
) -> Result<(), String> {
    if cancel.load(Ordering::Relaxed) {
        return Err("Cancelled.".to_string());
    }
    let mut cmd = Command::new(program);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0);
    if program != "pkexec" {
        cmd.env("PATH", devtools::tool_path());
        cmd.env("HOMEBREW_NO_ANALYTICS", "1");
    }
    let mut child = cmd
        .spawn()
        .map_err(|_| format!("{program} could not be started."))?;
    let (line_tx, line_rx) = channel::<String>();
    let mut readers = Vec::new();
    if let Some(out) = child.stdout.take() {
        let t = line_tx.clone();
        readers.push(std::thread::spawn(move || {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                let _ = t.send(line);
            }
        }));
    }
    if let Some(err) = child.stderr.take() {
        let t = line_tx.clone();
        readers.push(std::thread::spawn(move || {
            for line in BufReader::new(err).lines().map_while(Result::ok) {
                let _ = t.send(line);
            }
        }));
    }
    drop(line_tx);
    let mut last_detail = title.to_string();
    let mut within: Option<i32> = None;
    let mut cancel_sent = false;
    let mut cancel_time = Instant::now();
    let status: Option<std::process::ExitStatus> = loop {
        while let Ok(line) = line_rx.try_recv() {
            let line = line.trim().to_string();
            if line.is_empty() {
                continue;
            }
            last_detail = line.chars().take(160).collect();
            if flatpak {
                if let Some((text, p)) = parse_flatpak(&line) {
                    last_detail = text.chars().take(160).collect();
                    within = Some(p);
                }
            }
            let _ = tx.send(Ev::JobProgress {
                detail: last_detail.clone(),
                percent: overall(step_count, step_index, within),
            });
        }
        match child.try_wait() {
            Ok(Some(st)) => break Some(st),
            Ok(None) => {}
            Err(_) => break None,
        }
        if cancel.load(Ordering::Relaxed) && !cancel_sent {
            cancel_sent = true;
            cancel_time = Instant::now();
            kill_group(&mut child, libc::SIGINT);
            let _ = tx.send(Ev::JobProgress {
                detail: "Cancelling…".into(),
                percent: -1,
            });
        } else if cancel_sent {
            let elapsed = cancel_time.elapsed();
            if elapsed > Duration::from_secs(8) && elapsed < Duration::from_millis(8300) {
                kill_group(&mut child, libc::SIGTERM);
            } else if elapsed > Duration::from_secs(16) && elapsed < Duration::from_millis(16300) {
                kill_group(&mut child, libc::SIGKILL);
            }
        }
        std::thread::sleep(Duration::from_millis(25));
    };
    for r in readers {
        let _ = r.join();
    }
    if cancel.load(Ordering::Relaxed) {
        return Err("__cancelled__".into());
    }
    if status.map(|s| s.success()).unwrap_or(false) {
        Ok(())
    } else {
        Err(last_detail)
    }
}

#[allow(clippy::too_many_arguments)]
fn download_step(
    title: &str,
    url: &str,
    path: &str,
    sha256: &str,
    sha256_url: &str,
    cats: &[CatCfg],
    tx: &Sender<Ev>,
    cancel: &AtomicBool,
) -> Result<(), String> {
    let mut try_url = url.to_string();
    let mut try_sum_url = sha256_url.to_string();
    let part = format!("{path}.part");
    let mut attempt = 0;
    loop {
        attempt += 1;
        if cancel.load(Ordering::Relaxed) {
            return Err("__cancelled__".into());
        }
        let _ = tx.send(Ev::JobProgress {
            detail: title.to_string(),
            percent: -1,
        });
        if let Some(parent) = std::path::Path::new(&part).parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let mut cmd = Command::new("curl");
        cmd.args([
            "-fsSL",
            "--max-time",
            "900",
            "--retry",
            "1",
            "-A",
            "AsimaAppCenter/0.1 (+https://github.com/asimaos/asimaos-cosmic)",
            "-o",
            &part,
            &try_url,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0);
        let mut child = cmd
            .spawn()
            .map_err(|_| "curl could not be started.".to_string())?;
        let ok = loop {
            if cancel.load(Ordering::Relaxed) {
                kill_group(&mut child, libc::SIGTERM);
                let _ = child.wait();
                let _ = std::fs::remove_file(&part);
                return Err("__cancelled__".into());
            }
            match child.try_wait() {
                Ok(Some(st)) => break st.success(),
                Ok(None) => {}
                Err(_) => break false,
            }
            std::thread::sleep(Duration::from_millis(50));
        };
        if !ok {
            let _ = std::fs::remove_file(&part);
            if attempt == 1 {
                if let Some(alt) = alternative(&try_url, cats) {
                    try_url = alt;
                    if !try_sum_url.is_empty() {
                        if let Some(alt_sum) = alternative(&try_sum_url, cats) {
                            try_sum_url = alt_sum;
                        }
                    }
                    continue;
                }
            }
            return Err("The download failed.".into());
        }
        let mut expected = sha256.to_string();
        if expected.is_empty() && !try_sum_url.is_empty() {
            let (text, ok) = net::curl_text(&try_sum_url, None);
            if !ok {
                let _ = std::fs::remove_file(&part);
                return Err("Its checksum couldn't be downloaded.".into());
            }
            let name = std::path::Path::new(path)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            match net::checksum_line(&text, &name) {
                Some(h) => expected = h,
                None => {
                    let _ = std::fs::remove_file(&part);
                    return Err("Its checksum file holds no checksum.".into());
                }
            }
        }
        if !expected.is_empty() {
            let got = net::file_sha256(&part).unwrap_or_default();
            if !got.eq_ignore_ascii_case(&expected) {
                let _ = std::fs::remove_file(&part);
                return Err("The download doesn't match its checksum.".into());
            }
        }
        let _ = std::fs::remove_file(path);
        if std::fs::rename(&part, path).is_err() {
            let _ = std::fs::remove_file(&part);
            return Err(format!("{path} can't be written."));
        }
        return Ok(());
    }
}

fn appimage_update_info(path: &str) -> String {
    let Ok(mut f) = std::fs::File::open(path) else {
        return String::new();
    };
    let mut h = [0u8; 64];
    if f.read_exact(&mut h).is_err() || &h[0..4] != b"\x7fELF" || h[4] != 2 || h[5] != 1 {
        return String::new();
    }
    let le = |b: &[u8], at: usize, n: usize| -> u64 {
        let mut v = 0u64;
        for i in (0..n).rev() {
            v = (v << 8) | b[at + i] as u64;
        }
        v
    };
    let shoff = le(&h, 0x28, 8);
    let entry = le(&h, 0x3A, 2);
    let count = le(&h, 0x3C, 2);
    let names = le(&h, 0x3E, 2);
    if entry != 64 || count == 0 || count > 512 || names >= count {
        return String::new();
    }
    if f.seek(SeekFrom::Start(shoff)).is_err() {
        return String::new();
    }
    let mut sh = vec![0u8; (count as usize) * 64];
    if f.read_exact(&mut sh).is_err() {
        return String::new();
    }
    let n = names as usize * 64;
    let str_off = le(&sh, n + 0x18, 8);
    let str_size = le(&sh, n + 0x20, 8);
    if str_size == 0 || str_size > 65536 {
        return String::new();
    }
    if f.seek(SeekFrom::Start(str_off)).is_err() {
        return String::new();
    }
    let mut table = vec![0u8; str_size as usize];
    if f.read_exact(&mut table).is_err() {
        return String::new();
    }
    for i in 0..count as usize {
        let name = le(&sh, i * 64, 4) as usize;
        if name >= table.len() {
            continue;
        }
        let rest = &table[name..];
        let end = rest.iter().position(|&c| c == 0).unwrap_or(rest.len());
        if &rest[..end] != b".upd_info" {
            continue;
        }
        let off = le(&sh, i * 64 + 0x18, 8);
        let size = le(&sh, i * 64 + 0x20, 8);
        if size == 0 || size > 4096 || f.seek(SeekFrom::Start(off)).is_err() {
            return String::new();
        }
        let mut data = vec![0u8; size as usize];
        if f.read_exact(&mut data).is_err() {
            return String::new();
        }
        let cut = data.iter().position(|&c| c == 0).unwrap_or(data.len());
        return String::from_utf8_lossy(&data[..cut]).trim().to_string();
    }
    String::new()
}

fn set_exec(path: &str) -> bool {
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    let mut perms = meta.permissions();
    let mode = perms.mode();
    perms.set_mode(mode | 0o755);
    std::fs::set_permissions(path, perms).is_ok()
}

fn run_action(a: &Action) -> Result<(), String> {
    match a {
        Action::WriteFile { path, content } => {
            if let Some(parent) = std::path::Path::new(path).parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            std::fs::write(path, content).map_err(|e| e.to_string())
        }
        Action::WriteAppImageMenu {
            file,
            icon,
            name,
            slug,
            repo,
            tag,
            comment,
            categories,
        } => {
            set_exec(file);
            let _ = std::fs::create_dir_all(devtools::menu_dir());
            let icon_path = if !icon.is_empty() && std::path::Path::new(icon).exists() {
                icon.clone()
            } else {
                "application-x-executable".to_string()
            };
            let cats = if categories.is_empty() {
                "Utility".to_string()
            } else {
                categories.join(";")
            };
            let body = format!(
                "[Desktop Entry]\nType=Application\nName={name}\nComment={comment}\nExec=\"{file}\" %U\nIcon={icon_path}\nCategories={cats};\nTerminal=false\nX-AsimaOS-AppImage={file}\nX-AsimaOS-Name={name}\nX-AsimaOS-Source={repo}\nX-AsimaOS-Version={tag}\n"
            );
            let path = format!("{}/asimaos-appimage-{slug}.desktop", devtools::menu_dir());
            std::fs::write(&path, body).map_err(|e| e.to_string())
        }
        Action::RemoveFiles { paths } => {
            for p in paths {
                if !p.is_empty() && std::path::Path::new(p).exists() {
                    let _ = std::fs::remove_file(p);
                }
            }
            Ok(())
        }
        Action::RemoveAppImage {
            file,
            entry,
            icon,
            command,
        } => {
            let mut ok = true;
            if !file.is_empty() && std::path::Path::new(file).exists() {
                ok = std::fs::remove_file(file).is_ok();
            }
            if !entry.is_empty() {
                let _ = std::fs::remove_file(entry);
            }
            if !command.is_empty()
                && std::fs::symlink_metadata(command)
                    .map(|m| m.file_type().is_symlink())
                    .unwrap_or(false)
            {
                let _ = std::fs::remove_file(command);
            }
            if icon.starts_with(&devtools::share()) {
                let _ = std::fs::remove_file(icon);
            }
            if ok {
                Ok(())
            } else {
                Err("Its file could not be removed.".into())
            }
        }
        Action::KeepPrevious { file } => {
            let dir = format!("{}/.previous", devtools::apps_dir());
            let _ = std::fs::create_dir_all(&dir);
            let name = std::path::Path::new(file)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let old = format!("{dir}/{name}");
            let _ = std::fs::remove_file(&old);
            std::fs::copy(file, &old)
                .map(|_| ())
                .map_err(|e| e.to_string())
        }
        Action::ChmodExec { file } => {
            if set_exec(file) {
                Ok(())
            } else {
                Err(format!("{file} can't be made runnable."))
            }
        }
        Action::PlaceAppImage {
            src,
            dest,
            slug,
            title,
            as_command,
        } => {
            let _ = std::fs::create_dir_all(devtools::apps_dir());
            if src != dest
                && std::fs::rename(src, dest).is_err()
                && std::fs::copy(src, dest).is_err()
            {
                return Err("The AppImage can't be moved to Applications.".into());
            }
            if !set_exec(dest) {
                return Err("The AppImage can't be made runnable.".into());
            }
            let mut command = String::new();
            if *as_command {
                let bin = format!("{}/.local/bin", devtools::home());
                let _ = std::fs::create_dir_all(&bin);
                let link = format!("{bin}/{slug}");
                let _ = std::fs::remove_file(&link);
                if std::os::unix::fs::symlink(dest, &link).is_ok() {
                    command = link;
                }
            }
            let _ = std::fs::create_dir_all(devtools::menu_dir());
            let update = appimage_update_info(dest);
            let mut body = format!(
                "[Desktop Entry]\nType=Application\nName={title}\nExec=\"{dest}\" %U\nIcon=application-x-executable\nCategories=Utility;\nTerminal=false\nX-AsimaOS-AppImage={dest}\nX-AsimaOS-Name={title}\n"
            );
            if !update.is_empty() {
                body.push_str(&format!("X-AsimaOS-UpdateInfo={update}\n"));
            }
            if !command.is_empty() {
                body.push_str(&format!("X-AsimaOS-Command={command}\n"));
            }
            let path = format!("{}/asimaos-appimage-{slug}.desktop", devtools::menu_dir());
            std::fs::write(&path, body).map_err(|e| e.to_string())
        }
        Action::RemoveDir { path } => {
            if std::path::Path::new(path).exists() {
                let _ = std::fs::remove_dir_all(path);
            }
            Ok(())
        }
        Action::Symlink { target, link } => {
            if let Some(parent) = std::path::Path::new(link).parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::remove_file(link);
            std::os::unix::fs::symlink(target, link).map_err(|e| e.to_string())
        }
    }
}

pub fn run_job(
    plan: JobPlan,
    tx: Sender<Ev>,
    cancel: std::sync::Arc<AtomicBool>,
    cats: Vec<CatCfg>,
) {
    let steps = plan.steps.clone();
    let n = steps.len();
    for (i, step) in steps.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            let _ = tx.send(Ev::JobDone {
                ok: false,
                detail: String::new(),
                cancelled: true,
            });
            return;
        }
        let result: Result<(), String> = match step {
            Step::Action { title, action } => {
                let _ = tx.send(Ev::JobProgress {
                    detail: title.clone(),
                    percent: overall(n, i, None),
                });
                run_action(action)
            }
            Step::Snap {
                title,
                method,
                path,
                body,
            } => {
                let _ = tx.send(Ev::JobProgress {
                    detail: title.clone(),
                    percent: overall(n, i, None),
                });
                snapd::change(method, path, body, &cancel, |p| {
                    let _ = tx.send(Ev::JobProgress {
                        detail: title.clone(),
                        percent: overall(n, i, Some(p)),
                    });
                })
            }
            Step::Unit { title, unit } => run_cmd(
                "pkexec",
                &["systemctl".into(), "start".into(), unit.clone()],
                false,
                title,
                i,
                n,
                &tx,
                &cancel,
            ),
            Step::Download {
                title,
                url,
                path,
                sha256,
                sha256_url,
            } => download_step(title, url, path, sha256, sha256_url, &cats, &tx, &cancel),
            Step::Cmd {
                title,
                program,
                args,
                flatpak,
            } => run_cmd(program, args, *flatpak, title, i, n, &tx, &cancel),
        };
        match result {
            Ok(()) => {}
            Err(e) if e == "__cancelled__" => {
                let _ = tx.send(Ev::JobDone {
                    ok: false,
                    detail: String::new(),
                    cancelled: true,
                });
                return;
            }
            Err(e) => {
                let _ = tx.send(Ev::JobDone {
                    ok: false,
                    detail: e,
                    cancelled: false,
                });
                return;
            }
        }
    }
    let _ = tx.send(Ev::JobDone {
        ok: true,
        detail: String::new(),
        cancelled: false,
    });
}

#[allow(dead_code)]
pub fn _unused(_: &JobPlan, _: &str) -> Value {
    Value::Null
}

#[allow(dead_code)]
fn _write_marker(_: &mut dyn Write) {}

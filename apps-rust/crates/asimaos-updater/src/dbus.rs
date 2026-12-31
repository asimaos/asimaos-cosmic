//! asimaos-updaterd's client contract (io.github.asimaos.Updater1 on the system bus; on a private
//! test bus with ASIMAOS_SERVICES_BUS=session it is the session bus, as the Qt app does).

use serde_json::Value;
use std::path::PathBuf;
use zbus::zvariant::{OwnedFd, OwnedObjectPath};
use zbus::{proxy, Connection};

pub const SERVICE: &str = "io.github.asimaos.Updater1";
pub const PATH: &str = "/io/github/asimaos/Updater1";

#[proxy(
    default_service = "io.github.asimaos.Updater1",
    default_path = "/io/github/asimaos/Updater1",
    interface = "io.github.asimaos.Updater1"
)]
pub trait Updater1 {
    fn status(&self) -> zbus::Result<String>;
    fn verify_update(&self, file: OwnedFd) -> zbus::Result<String>;
    fn apply_update(&self, file: OwnedFd) -> zbus::Result<String>;
    fn reinstall_version(&self, file: OwnedFd) -> zbus::Result<String>;

    #[zbus(signal)]
    fn job_progress(&self, job: &str, progress: f64, step: &str, detail: &str) -> zbus::Result<()>;

    #[zbus(signal)]
    fn job_finished(&self, job: &str, ok: bool, message: &str) -> zbus::Result<()>;
}

/// Whether the session uses a private test bus instead of the system bus.
pub fn use_session_bus() -> bool {
    std::env::var("ASIMAOS_SERVICES_BUS").is_ok_and(|v| v == "session")
}

/// Connects and builds the proxy; `None` when the service isn't reachable (the app then shows what
/// it can read and says that changes need the service, as the Qt app does).
pub async fn connect() -> Option<Updater1Proxy<'static>> {
    let conn = if use_session_bus() {
        Connection::session().await
    } else {
        Connection::system().await
    }
    .ok()?;
    let proxy = Updater1Proxy::builder(&conn)
        .destination(SERVICE)
        .ok()?
        .path(PATH)
        .ok()?
        .build()
        .await
        .ok()?;
    Some(proxy)
}

pub async fn status(proxy: &Updater1Proxy<'static>) -> Option<Value> {
    let text = proxy.status().await.ok()?;
    serde_json::from_str(&text).ok()
}

/// Opens the update file and hands the service its descriptor (the service never reads the
/// person's home). Returns the verification report as JSON.
pub async fn verify_update(
    proxy: &Updater1Proxy<'static>,
    path: &std::path::Path,
) -> Option<Value> {
    let file = std::fs::File::open(path).ok()?;
    let fd: OwnedFd = std::os::fd::OwnedFd::from(file).into();
    let text = proxy.verify_update(fd).await.ok()?;
    serde_json::from_str(&text).ok()
}

/// Installs the verified file (`reinstall`: a fresh copy of the running version, D21). Returns the
/// job id the JobProgress/JobFinished signals carry.
pub async fn install(
    proxy: &Updater1Proxy<'static>,
    path: &std::path::Path,
    reinstall: bool,
) -> Result<String, String> {
    let file = std::fs::File::open(path).map_err(|e| format!("That file can't be opened: {e}"))?;
    let fd: OwnedFd = std::os::fd::OwnedFd::from(file).into();
    let r = if reinstall {
        proxy.reinstall_version(fd).await
    } else {
        proxy.apply_update(fd).await
    };
    r.map_err(|e| service_error(&e))
}

/// A D-Bus error as a plain sentence for people: the service's own message for a refusal.
pub fn service_error(e: &zbus::Error) -> String {
    match e {
        zbus::Error::MethodError(_, Some(msg), _) if !msg.is_empty() => msg.clone(),
        zbus::Error::MethodError(name, _, _)
            if name.as_str() == "org.freedesktop.DBus.Error.AccessDenied" =>
        {
            "Not changed: permission wasn't given.".into()
        }
        other => other.to_string(),
    }
}

/// Runs `cmd` and returns trimmed stdout, or empty when it fails.
pub fn run(program: &str, args: &[&str]) -> String {
    std::process::Command::new(program)
        .args(args)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

/// os-release as a key/value map (IMAGE_VERSION, IMAGE_ID, PRETTY_NAME, …).
pub fn os_release() -> std::collections::HashMap<String, String> {
    let mut out = std::collections::HashMap::new();
    for p in ["/usr/lib/os-release", "/etc/os-release"] {
        let Ok(text) = std::fs::read_to_string(p) else {
            continue;
        };
        for line in text.lines() {
            let line = line.trim();
            if line.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = line.split_once('=') {
                let v = v.trim().trim_matches('"').trim_matches('\'');
                out.insert(k.to_string(), v.to_string());
            }
        }
        break;
    }
    out
}

/// The public version people see: YYYY.MM.N. The earlier 2027.01.02 migration build's boot/update
/// identity carried a fourth part apps never showed (D81, D85, as Util::displayVersion).
pub fn display_version(v: &str) -> String {
    let p: Vec<&str> = v.split('.').collect();
    if p.len() == 4
        && p.iter().all(|x| x.parse::<u32>().is_ok())
        && p[0].parse::<u32>().unwrap_or(0) >= 2027
    {
        return format!("{}.{}.{}", p[0], p[1], p[2]);
    }
    v.to_string()
}

/// The sentence form of a service message (capital first letter).
pub fn sentence(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// The newest other image in @slots (mounted read-only at /run/initramfs/slots), for the sidebar
/// when the service isn't running.
pub fn slot_versions() -> Vec<String> {
    let dir = PathBuf::from("/run/initramfs/slots");
    let mut v: Vec<String> = std::fs::read_dir(&dir)
        .map(|rd| {
            rd.flatten()
                .filter_map(|e| {
                    let n = e.file_name().to_string_lossy().into_owned();
                    n.strip_prefix("usr_")
                        .and_then(|r| r.strip_suffix(".erofs"))
                        .map(String::from)
                })
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v.reverse();
    v
}

/// The service's own path is never a plain file read here: this helper exists for the tests only.
#[allow(dead_code)]
pub async fn proxy_for(conn: &Connection) -> Option<Updater1Proxy<'static>> {
    Updater1Proxy::builder(conn)
        .destination(SERVICE)
        .ok()?
        .path(PATH)
        .ok()?
        .build()
        .await
        .ok()
}

#[allow(dead_code)]
fn _type_check(_: OwnedObjectPath) {}

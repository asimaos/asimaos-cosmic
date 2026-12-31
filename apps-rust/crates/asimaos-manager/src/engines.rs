//! Asima OS Manager's data for the system pages (asimaos-maintenanced / Maintenance1 and what an
//! unprivileged process reads), the device pages (Manager1 and sysfs), host storage/GPU/ports,
//! fingerprint and face sign-in.

use crate::service::{self, MArgs};
use crate::sys::{self, Battery, Biometrics, Device, DisplayState, PowerState, ShieldState};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone)]
pub enum Ev {
    MaintStatus(Value),
    MaintChanges(Vec<Value>),
    MaintResult {
        tag: &'static str,
        result: Result<Value, String>,
    },
    ManagerStatus(Value),
    Toast(String, String),
    Diff {
        path: String,
        diff: String,
    },
    HostStorage(Value),
    RescueSticks(Value),
    FingerprintChanged(FingerStatus),
    FingerprintFinished(bool, String),
    FaceChanged(FaceStatus),
    FaceFinished(bool, String),
    Ddc(Vec<sys::Monitor>),
    BatteryHistory(Vec<(f64, f64, i64)>),
    Extras(bool, bool),
    Network(Value),
    Ports(Vec<PortInfo>),
    HealthExtras {
        disks: Vec<Value>,
        start_time: Value,
        timers: Vec<Value>,
    },
}

#[derive(Debug, Clone, Default)]
pub struct FingerStatus {
    pub available: bool,
    pub reader: String,
    pub enrolled: Vec<String>,
    pub enrolling: bool,
    pub finger: String,
    pub stage: i32,
    pub stages: i32,
    pub message: String,
}

#[derive(Debug, Clone, Default)]
pub struct FaceStatus {
    pub camera: String,
    pub camera_kind: String,
    pub webcam: String,
    pub service: bool,
    pub faces: Vec<String>,
    pub enrolling: bool,
    pub progress: f64,
    pub hint: String,
    pub message: String,
}

pub const FINGERS: [(&str, &str); 10] = [
    ("right-index-finger", "Right index finger"),
    ("left-index-finger", "Left index finger"),
    ("right-thumb", "Right thumb"),
    ("left-thumb", "Left thumb"),
    ("right-middle-finger", "Right middle finger"),
    ("left-middle-finger", "Left middle finger"),
    ("right-ring-finger", "Right ring finger"),
    ("left-ring-finger", "Left ring finger"),
    ("right-little-finger", "Right little finger"),
    ("left-little-finger", "Left little finger"),
];

pub fn finger_title(id: &str) -> String {
    FINGERS
        .iter()
        .find(|f| f.0 == id)
        .map(|f| f.1.to_string())
        .unwrap_or_else(|| id.to_string())
}

pub fn face_message(hint: &str) -> String {
    match hint {
        "look" | "straight" => "Look straight at the screen",
        "turn-left" => "Slowly turn your head to the left",
        "turn-right" => "Slowly turn your head to the right",
        "nod-up" => "Tilt your head up a little",
        "nod-down" => "Tilt your head down a little",
        "blink" => "Look at the screen and blink three times",
        "closer" => "Move a little closer",
        "farther" => "Move back a little",
        "hold" => "Hold still…",
        _ => "",
    }
    .to_string()
}

// ─────────────────────────────────────────────────────────────── managerd calls

pub fn manager_status(tx: Sender<Ev>) {
    std::thread::spawn(move || {
        if let Ok(v) = service::manager_status() {
            let _ = tx.send(Ev::ManagerStatus(v));
        }
    });
}

pub fn manager_set_bool_async(tx: Sender<Ev>, area: &str, key: &str, on: bool) {
    let area = area.to_string();
    let key = key.to_string();
    std::thread::spawn(move || {
        if let Err(e) = service::manager_set_bool(&area, &key, on) {
            let _ = tx.send(Ev::Toast(e, "warn".into()));
        }
    });
}

pub fn manager_set_shield_async(tx: Sender<Ev>, key: &str, value: &str) {
    let key = key.to_string();
    let value = value.to_string();
    std::thread::spawn(move || {
        if let Err(e) = service::manager_set_shield(&key, &value) {
            let _ = tx.send(Ev::Toast(e, "warn".into()));
        }
    });
}

// ─────────────────────────────────────────────────────────────── maintenance calls

pub fn call_maint_async(tx: Sender<Ev>, tag: &'static str, method: &'static str, args: MArgs) {
    std::thread::spawn(move || {
        let result = service::call_maintenance(method, args);
        let _ = tx.send(Ev::MaintResult { tag, result });
    });
}

pub fn refresh_maint_async(tx: Sender<Ev>) {
    let tx2 = tx.clone();
    std::thread::spawn(move || {
        if let Ok(v) = service::call_maintenance("Status", MArgs::None) {
            let _ = tx2.send(Ev::MaintStatus(v));
        }
    });
    let tx3 = tx;
    std::thread::spawn(move || {
        if let Ok(Value::String(text)) = service::call_maintenance("EtcChanges", MArgs::None) {
            if let Ok(Value::Array(list)) = serde_json::from_str::<Value>(&text) {
                let _ = tx3.send(Ev::MaintChanges(list));
            }
            return;
        }
        if let Ok(Value::Array(list)) = service::call_maintenance("EtcChanges", MArgs::None) {
            let _ = tx3.send(Ev::MaintChanges(list));
        }
    });
}

pub fn request_maint_status(tx: Sender<Ev>) {
    std::thread::spawn(move || {
        if let Ok(v) = service::call_maintenance("Status", MArgs::None) {
            let _ = tx.send(Ev::MaintStatus(v));
        }
    });
}

pub fn request_maint_changes(tx: Sender<Ev>) {
    std::thread::spawn(move || {
        let res = service::call_maintenance("EtcChanges", MArgs::None);
        if let Ok(v) = res {
            let list = match v {
                Value::String(s) => serde_json::from_str::<Value>(&s)
                    .ok()
                    .and_then(|x| x.as_array().cloned())
                    .unwrap_or_default(),
                Value::Array(a) => a,
                _ => Vec::new(),
            };
            let _ = tx.send(Ev::MaintChanges(list));
        }
    });
}

pub fn request_etc_diff(tx: Sender<Ev>, path: String) {
    std::thread::spawn(move || {
        if let Ok(r) = service::call_maintenance("EtcDiff", MArgs::S(path.clone())) {
            let diff = match r {
                Value::String(s) => s,
                _ => String::new(),
            };
            let _ = tx.send(Ev::Diff { path, diff });
        }
    });
}

pub fn request_host_storage(tx: Sender<Ev>) {
    std::thread::spawn(move || {
        if let Ok(v) = service::call_maintenance("Storage", MArgs::None) {
            let _ = tx.send(Ev::HostStorage(v));
        }
    });
}

pub fn request_rescue_sticks(tx: Sender<Ev>) {
    std::thread::spawn(move || {
        if let Ok(v) = service::call_maintenance("RescueSticks", MArgs::None) {
            let _ = tx.send(Ev::RescueSticks(v));
        }
    });
}

pub fn request_battery_history(tx: Sender<Ev>) {
    std::thread::spawn(move || {
        let mut out = Vec::new();
        if let Ok(text) = std::fs::read_to_string("/var/lib/asimaos/battery-history") {
            for line in text.lines() {
                let f: Vec<&str> = line.split_whitespace().collect();
                if f.len() >= 2 {
                    if let Ok(v) = f[1].parse::<f64>() {
                        let cycles = f.get(2).and_then(|c| c.parse::<i64>().ok()).unwrap_or(0);
                        // The date is YYYY-MM-DD: approximate with 0 when parsing needs more; the view shows text.
                        out.push((0.0, v, cycles));
                    }
                }
            }
        }
        let _ = tx.send(Ev::BatteryHistory(out));
    });
}

pub fn request_extras(tx: Sender<Ev>) {
    std::thread::spawn(move || {
        let installed =
            std::path::Path::new("/usr/lib/systemd/system/coolercontrold.service").exists();
        let running = installed
            && Command::new("systemctl")
                .args(["is-active", "coolercontrold.service"])
                .output()
                .ok()
                .map(|o| String::from_utf8_lossy(&o.stdout).trim() == "active")
                .unwrap_or(false);
        let _ = tx.send(Ev::Extras(installed, running));
    });
}

// ─────────────────────────────────────────────────────────────── fingerprint (fprintd)

fn fprint_proxy<'a>(
    conn: &'a zbus::blocking::Connection,
    path: &'a str,
) -> Result<zbus::blocking::Proxy<'a>, String> {
    let path = zbus::zvariant::ObjectPath::try_from(path.to_string()).map_err(|e| e.to_string())?;
    zbus::blocking::Proxy::new(
        conn,
        "net.reactivated.Fprint",
        path,
        "net.reactivated.Fprint.Device",
    )
    .map_err(|e| e.to_string())
}

fn prop_get_proxy<'a>(
    conn: &'a zbus::blocking::Connection,
    path: &'a str,
) -> Option<zbus::blocking::Proxy<'a>> {
    zbus::blocking::Proxy::new(
        conn,
        "net.reactivated.Fprint",
        path,
        "org.freedesktop.DBus.Properties",
    )
    .ok()
}

fn prop_get_string(
    conn: &zbus::blocking::Connection,
    path: &str,
    iface: &str,
    name: &str,
) -> Option<String> {
    let props = prop_get_proxy(conn, path)?;
    let reply = props.call_method("Get", &(iface, name)).ok()?;
    let v: zbus::zvariant::OwnedValue = reply.body().deserialize().ok()?;
    String::try_from(v).ok()
}

fn prop_get_i32(
    conn: &zbus::blocking::Connection,
    path: &str,
    iface: &str,
    name: &str,
) -> Option<i32> {
    let props = prop_get_proxy(conn, path)?;
    let reply = props.call_method("Get", &(iface, name)).ok()?;
    let v: zbus::zvariant::OwnedValue = reply.body().deserialize().ok()?;
    i32::try_from(v).ok()
}

pub fn fingerprint_refresh() -> FingerStatus {
    let mut st = FingerStatus::default();
    let Ok(conn) = sys::system_connection().ok_or("no bus") else {
        return st;
    };
    let Ok(manager) = zbus::blocking::Proxy::new(
        &conn,
        "net.reactivated.Fprint",
        "/net/reactivated/Fprint/Manager",
        "net.reactivated.Fprint.Manager",
    ) else {
        return st;
    };
    let Ok(reply) = manager.call_method("GetDefaultDevice", &()) else {
        return st;
    };
    let Ok(path) = reply
        .body()
        .deserialize::<zbus::zvariant::OwnedObjectPath>()
        .map(|p| p.to_string())
    else {
        return st;
    };
    st.available = true;
    st.reader =
        prop_get_string(&conn, &path, "net.reactivated.Fprint.Device", "name").unwrap_or_default();
    st.stages = prop_get_i32(
        &conn,
        &path,
        "net.reactivated.Fprint.Device",
        "num-enroll-stages",
    )
    .unwrap_or(8)
    .max(1);
    if let Ok(proxy) = fprint_proxy(&conn, &path) {
        if let Ok(r) = proxy.call_method(
            "ListEnrolledFingers",
            &(std::env::var("USER").unwrap_or_default(),),
        ) {
            if let Ok(list) = r.body().deserialize::<Vec<String>>() {
                st.enrolled = list;
            }
        }
    }
    st
}

pub fn fingerprint_enroll(tx: Sender<Ev>, finger: String) -> bool {
    let Ok(conn) = sys::system_connection().ok_or("no bus") else {
        let _ = tx.send(Ev::FingerprintFinished(
            false,
            "No fingerprint reader.".into(),
        ));
        return false;
    };
    let Ok(manager) = zbus::blocking::Proxy::new(
        &conn,
        "net.reactivated.Fprint",
        "/net/reactivated/Fprint/Manager",
        "net.reactivated.Fprint.Manager",
    ) else {
        let _ = tx.send(Ev::FingerprintFinished(
            false,
            "The fingerprint service isn't available.".into(),
        ));
        return false;
    };
    let Ok(reply) = manager.call_method("GetDefaultDevice", &()) else {
        let _ = tx.send(Ev::FingerprintFinished(
            false,
            "No fingerprint reader.".into(),
        ));
        return false;
    };
    let Ok(path) = reply
        .body()
        .deserialize::<zbus::zvariant::OwnedObjectPath>()
        .map(|p| p.to_string())
    else {
        let _ = tx.send(Ev::FingerprintFinished(
            false,
            "No fingerprint reader.".into(),
        ));
        return false;
    };
    let Ok(proxy) = fprint_proxy(&conn, &path) else {
        return false;
    };
    let user = std::env::var("USER").unwrap_or_default();
    if proxy.call_method("Claim", &(user.as_str(),)).is_err() {
        let _ = tx.send(Ev::FingerprintFinished(
            false,
            "The fingerprint reader is busy or not allowed.".into(),
        ));
        return false;
    }
    if proxy
        .call_method("EnrollStart", &(finger.as_str(),))
        .is_err()
    {
        let _ = proxy.call_method("EnrollStop", &());
        let _ = proxy.call_method("Release", &());
        let _ = tx.send(Ev::FingerprintFinished(
            false,
            "Could not start the fingerprint setup.".into(),
        ));
        return false;
    }
    drop(proxy);
    let path = path.to_string();
    let tx2 = tx.clone();
    std::thread::spawn(move || {
        let Ok(conn) = sys::system_connection().ok_or("no bus") else {
            return;
        };
        let Ok(proxy) = zbus::blocking::Proxy::new(
            &conn,
            "net.reactivated.Fprint",
            path.as_str(),
            "net.reactivated.Fprint.Device",
        ) else {
            return;
        };
        let Ok(signals) = proxy.receive_signal("EnrollStatus") else {
            return;
        };
        let mut st = FingerStatus {
            available: true,
            enrolling: true,
            finger: finger.clone(),
            ..Default::default()
        };
        for msg in signals {
            let Ok((result, _done)) = msg.body().deserialize::<(String, bool)>() else {
                continue;
            };
            let done = result == "enroll-completed"
                || result == "enroll-disconnected"
                || result == "enroll-data-full"
                || result == "enroll-duplicate";
            if result == "enroll-stage-passed" {
                st.stage += 1;
                st.message = format!(
                    "Lift your finger and touch again ({} of {})",
                    st.stage,
                    st.stages.max(8)
                );
            } else if result == "enroll-completed" {
                st.stage = st.stages.max(8);
                st.message = format!(
                    "Your {} is ready to use.",
                    finger_title(&finger).to_lowercase()
                );
            } else if result == "enroll-retry-scan" || result == "enroll-remove-and-retry" {
                st.message = "That didn't register. Touch the sensor again.".into();
            } else if result == "enroll-swipe-too-short" {
                st.message = "Too quick. Swipe a little slower.".into();
            } else if result == "enroll-finger-not-centered" {
                st.message = "Place your finger in the middle of the sensor.".into();
            } else if result == "enroll-duplicate" {
                st.message = "This finger is already set up.".into();
            } else if result == "enroll-data-full" {
                st.message = "The reader is full. Remove a fingerprint first.".into();
            } else if done {
                st.message = format!("The fingerprint reader stopped ({result}).");
            }
            let _ = tx2.send(Ev::FingerprintChanged(st.clone()));
            if done {
                let ok = result == "enroll-completed";
                st.enrolling = false;
                let _ = tx2.send(Ev::FingerprintChanged(st));
                let _ = tx2.send(Ev::FingerprintFinished(
                    ok,
                    if ok {
                        format!(
                            "Your {} is ready to use.",
                            finger_title(&finger).to_lowercase()
                        )
                    } else {
                        "Fingerprint setup didn't finish. Try again.".into()
                    },
                ));
                break;
            }
        }
        let conn2 = sys::system_connection();
        if let Some(conn) = conn2 {
            if let Ok(proxy) = zbus::blocking::Proxy::new(
                &conn,
                "net.reactivated.Fprint",
                path.as_str(),
                "net.reactivated.Fprint.Device",
            ) {
                let _ = proxy.call_method("EnrollStop", &());
                let _ = proxy.call_method("Release", &());
            }
        }
    });
    true
}

pub fn fingerprint_cancel() {
    let Some(conn) = sys::system_connection() else {
        return;
    };
    if let Ok(manager) = zbus::blocking::Proxy::new(
        &conn,
        "net.reactivated.Fprint",
        "/net/reactivated/Fprint/Manager",
        "net.reactivated.Fprint.Manager",
    ) {
        if let Ok(reply) = manager.call_method("GetDefaultDevice", &()) {
            if let Ok(path) = reply
                .body()
                .deserialize::<zbus::zvariant::OwnedObjectPath>()
                .map(|p| p.to_string())
            {
                if let Ok(proxy) = fprint_proxy(&conn, path.as_str()) {
                    let _ = proxy.call_method("EnrollStop", &());
                    let _ = proxy.call_method("Release", &());
                }
            }
        }
    }
}

pub fn fingerprint_remove_all(tx: Sender<Ev>) {
    std::thread::spawn(move || {
        let Ok(conn) = sys::system_connection().ok_or("no bus") else {
            let _ = tx.send(Ev::FingerprintFinished(
                false,
                "No fingerprint reader.".into(),
            ));
            return;
        };
        let manager = zbus::blocking::Proxy::new(
            &conn,
            "net.reactivated.Fprint",
            "/net/reactivated/Fprint/Manager",
            "net.reactivated.Fprint.Manager",
        );
        let Ok(manager) = manager else {
            return;
        };
        let Ok(reply) = manager.call_method("GetDefaultDevice", &()) else {
            return;
        };
        let Ok(path) = reply
            .body()
            .deserialize::<zbus::zvariant::OwnedObjectPath>()
            .map(|p| p.to_string())
        else {
            return;
        };
        if let Ok(proxy) = fprint_proxy(&conn, path.clone().as_str()) {
            let user = std::env::var("USER").unwrap_or_default();
            let _ = proxy.call_method("Claim", &(user.as_str(),));
            let ok = proxy.call_method("DeleteEnrolledFingers2", &()).is_ok();
            let _ = proxy.call_method("Release", &());
            let _ = tx.send(Ev::FingerprintFinished(
                ok,
                if ok {
                    "All fingerprints were removed.".into()
                } else {
                    "The fingerprints couldn't be removed.".into()
                },
            ));
        };
    });
}

// ─────────────────────────────────────────────────────────────── face (asimaos-faced / Face1)

fn face_prop(conn: &zbus::blocking::Connection, name: &str) -> String {
    let Ok(proxy) = zbus::blocking::Proxy::new(
        conn,
        "io.github.asimaos.Face1",
        "/io/github/asimaos/Face1",
        "org.freedesktop.DBus.Properties",
    ) else {
        return String::new();
    };
    if let Ok(reply) = proxy.call_method("Get", &("io.github.asimaos.Face1", name)) {
        if let Ok(v) = reply.body().deserialize::<zbus::zvariant::OwnedValue>() {
            if let Ok(s) = String::try_from(v) {
                return s;
            }
        }
    }
    String::new()
}

pub fn face_refresh() -> FaceStatus {
    let mut st = FaceStatus::default();
    if let Ok(conn) = service::face_connection() {
        let proxy = zbus::blocking::Proxy::new(
            &conn,
            "io.github.asimaos.Face1",
            "/io/github/asimaos/Face1",
            "io.github.asimaos.Face1",
        );
        if let Ok(proxy) = proxy {
            st.service = true;
            st.camera = face_prop(&conn, "Camera");
            st.camera_kind = face_prop(&conn, "CameraKind");
            st.webcam = face_prop(&conn, "Webcam");
            if let Ok(r) = proxy.call_method("ListFaces", &()) {
                if let Ok(list) = r.body().deserialize::<Vec<String>>() {
                    st.faces = list;
                }
            }
        }
    }
    if st.camera.is_empty() && !st.service {
        if let Ok(rd) = std::fs::read_dir("/sys/class/video4linux") {
            for e in rd.flatten() {
                let name = std::fs::read_to_string(e.path().join("name"))
                    .unwrap_or_default()
                    .trim()
                    .to_string();
                if name.contains("IR") || name.to_lowercase().contains("infrared") {
                    st.camera = name;
                    st.camera_kind = "infrared".into();
                    break;
                }
            }
        }
    }
    st
}

pub fn face_enroll(tx: Sender<Ev>, label: String) -> bool {
    let Ok(conn) = service::face_connection().map_err(|_| "no bus") else {
        let _ = tx.send(Ev::FaceFinished(
            false,
            "Face sign-in needs the Asima OS face service.".into(),
        ));
        return false;
    };
    let Ok(proxy) = zbus::blocking::Proxy::new(
        &conn,
        "io.github.asimaos.Face1",
        "/io/github/asimaos/Face1",
        "io.github.asimaos.Face1",
    ) else {
        let _ = tx.send(Ev::FaceFinished(
            false,
            "Face sign-in needs the Asima OS face service.".into(),
        ));
        return false;
    };
    if proxy.call_method("Enroll", &(label.as_str(),)).is_err() {
        let _ = tx.send(Ev::FaceFinished(
            false,
            "Face sign-in needs the Asima OS face service.".into(),
        ));
        return false;
    }
    let tx2 = tx.clone();
    std::thread::spawn(move || {
        let Ok(conn) = service::face_connection().map_err(|_| "no bus") else {
            return;
        };
        let Ok(proxy) = zbus::blocking::Proxy::new(
            &conn,
            "io.github.asimaos.Face1",
            "/io/github/asimaos/Face1",
            "io.github.asimaos.Face1",
        ) else {
            return;
        };
        let (ch_tx, ch_rx) = std::sync::mpsc::channel::<(bool, String, String, f64)>();
        let txp = ch_tx.clone();
        if let Ok(progress) = proxy.receive_signal("EnrollProgress") {
            let txp = txp.clone();
            std::thread::spawn(move || {
                for msg in progress {
                    if let Ok((p, hint)) = msg.body().deserialize::<(f64, String)>() {
                        let _ = txp.send((true, hint, String::new(), p));
                    }
                }
            });
        }
        if let Ok(done) = proxy.receive_signal("EnrollDone") {
            std::thread::spawn(move || {
                for msg in done {
                    if let Ok((ok, message)) = msg.body().deserialize::<(bool, String)>() {
                        let _ =
                            txp.send((false, String::new(), message, if ok { 1.0 } else { 0.0 }));
                    }
                }
            });
        }
        for (progress, hint, message, p) in ch_rx {
            if progress {
                let st = FaceStatus {
                    enrolling: true,
                    progress: p,
                    hint: hint.clone(),
                    message: face_message(&hint),
                    ..Default::default()
                };
                let _ = tx2.send(Ev::FaceChanged(st));
            } else {
                let ok = p >= 1.0;
                let _ = tx2.send(Ev::FaceChanged(FaceStatus {
                    enrolling: false,
                    progress: p,
                    ..Default::default()
                }));
                let _ = tx2.send(Ev::FaceFinished(
                    ok,
                    if ok {
                        "Face sign-in is ready.".into()
                    } else if message.is_empty() {
                        "Face setup didn't finish. Try again.".into()
                    } else {
                        message
                    },
                ));
                break;
            }
        }
    });
    true
}

pub fn face_cancel() {
    if let Ok(conn) = service::face_connection() {
        if let Ok(proxy) = zbus::blocking::Proxy::new(
            &conn,
            "io.github.asimaos.Face1",
            "/io/github/asimaos/Face1",
            "io.github.asimaos.Face1",
        ) {
            let _ = proxy.call_method("Cancel", &());
        }
    }
}

pub fn face_remove_all(tx: Sender<Ev>) {
    std::thread::spawn(move || {
        let result = (|| -> Result<(), String> {
            let conn = service::face_connection()?;
            let proxy = zbus::blocking::Proxy::new(
                &conn,
                "io.github.asimaos.Face1",
                "/io/github/asimaos/Face1",
                "io.github.asimaos.Face1",
            )
            .map_err(|e| e.to_string())?;
            proxy
                .call_method("DeleteAll", &())
                .map(|_| ())
                .map_err(|e| e.to_string())
        })();
        match result {
            Ok(_) => {
                let _ = tx.send(Ev::FaceFinished(
                    true,
                    "Face data removed from this device.".into(),
                ));
            }
            Err(_) => {
                let _ = tx.send(Ev::FaceFinished(
                    false,
                    "Face data couldn't be removed.".into(),
                ));
            }
        }
    });
}

// ─────────────────────────────────────────────────────────────── host: GPU, ports

#[derive(Debug, Clone, Default)]
pub struct GpuInfo {
    pub address: String,
    pub slot: String,
    pub name: String,
    pub screen: bool,
    pub driver: String,
    pub kept: bool,
    pub ready: bool,
    pub shared: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Passthrough {
    pub iommu: bool,
    pub kept: String,
    pub gpus: Vec<GpuInfo>,
}

pub type GpuInfoList = Passthrough;

fn pci_name(address: &str) -> String {
    let out = Command::new("lspci")
        .args(["-mm", "-s", address])
        .stderr(Stdio::null())
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    let q: Vec<&str> = out.split('"').collect();
    if q.len() >= 6 {
        format!("{} {}", q[3], q[5])
            .replace(" Corporation", "")
            .trim()
            .to_string()
    } else {
        address.to_string()
    }
}

pub fn read_passthrough() -> Passthrough {
    let root = "/sys/bus/pci/devices";
    let mut kept = String::new();
    if let Ok(text) = std::fs::read_to_string("/etc/asimaos/passthrough.conf") {
        for line in text.lines() {
            if let Some(v) = line.strip_prefix("GPU=") {
                kept = v.to_string();
            }
        }
    }
    let mut gpus = Vec::new();
    if let Ok(rd) = std::fs::read_dir(root) {
        let mut dirs: Vec<String> = rd
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        dirs.sort();
        for address in dirs {
            let dev = format!("{root}/{address}");
            if !sys::read_trimmed(&format!("{dev}/class")).starts_with("0x03") {
                continue;
            }
            let slot = address.split('.').next().unwrap_or("").to_string();
            let driver = std::fs::read_link(format!("{dev}/driver"))
                .ok()
                .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
                .unwrap_or_default();
            let mut shared = Vec::new();
            if let Ok(grd) = std::fs::read_dir(format!("{dev}/iommu_group/devices")) {
                let mut others: Vec<String> = grd
                    .flatten()
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .collect();
                others.sort();
                for other in others {
                    if other.starts_with(&slot) {
                        continue;
                    }
                    if sys::read_trimmed(&format!("{root}/{other}/class")).starts_with("0x0604") {
                        continue;
                    }
                    shared.push(pci_name(&other));
                }
            }
            gpus.push(GpuInfo {
                name: pci_name(&address),
                screen: sys::read_trimmed(&format!("{dev}/boot_vga")) == "1",
                driver,
                kept: slot == kept,
                ready: std::fs::read_link(format!("{dev}/driver"))
                    .ok()
                    .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
                    .map(|d| d == "vfio-pci")
                    .unwrap_or(false),
                address,
                slot,
                shared,
            });
        }
    }
    let iommu = std::fs::read_dir("/sys/kernel/iommu_groups")
        .map(|rd| rd.flatten().next().is_some())
        .unwrap_or(false);
    Passthrough { iommu, kept, gpus }
}

pub fn start_unit_async(tx: Sender<Ev>, unit: String, started: String) {
    std::thread::spawn(move || {
        let status = Command::new("pkexec")
            .args(["systemctl", "start", &unit])
            .status();
        match status {
            Ok(s) if s.success() => {
                let _ = tx.send(Ev::Toast(started, "info".into()));
            }
            _ => {
                let _ = tx.send(Ev::Toast(
                    "Not allowed: the administrator's password is needed.".into(),
                    "warn".into(),
                ));
            }
        }
    });
}

#[derive(Debug, Clone, Default)]
pub struct PortInfo {
    pub port: i32,
    pub protocol: String,
    pub local: bool,
    pub program: String,
    pub kind: String,
}

pub fn read_ports() -> Vec<PortInfo> {
    let mut published: HashMap<String, String> = HashMap::new();
    if let Ok(out) = Command::new("podman")
        .args(["ps", "--format", "json"])
        .stderr(Stdio::null())
        .output()
    {
        if let Ok(Value::Array(arr)) = serde_json::from_slice::<Value>(&out.stdout) {
            for v in arr {
                let names = v["Names"].as_array().cloned().unwrap_or_default();
                let cname = names
                    .first()
                    .and_then(|n| n.as_str())
                    .unwrap_or("")
                    .to_string();
                for p in v["Ports"].as_array().into_iter().flatten() {
                    let port = p["host_port"].as_i64().unwrap_or(0);
                    let proto = p["protocol"].as_str().unwrap_or("tcp");
                    if port > 0 {
                        published.insert(format!("{port}/{proto}"), cname.clone());
                    }
                }
            }
        }
    }
    let mut ports: Vec<PortInfo> = Vec::new();
    let mut seen = HashSet::new();
    if let Ok(out) = Command::new("ss")
        .args(["-Htulnp"])
        .stderr(Stdio::null())
        .output()
    {
        for line in String::from_utf8_lossy(&out.stdout).lines() {
            let f: Vec<&str> = line.split_whitespace().collect();
            if f.len() < 5 {
                continue;
            }
            let proto = f[0];
            let local = f[4];
            let port: i32 = local
                .rsplit(':')
                .next()
                .and_then(|p| p.parse().ok())
                .unwrap_or(0);
            let host = local.rsplit_once(':').map(|(h, _)| h).unwrap_or("");
            let loopback =
                host.starts_with("127.") || host == "[::1]" || host.starts_with("[::ffff:127.");
            let key = format!("{port}/{proto}");
            if port <= 0 || !seen.insert(key.clone()) {
                continue;
            }
            let program = extract_users(line);
            let container = published.get(&key).cloned().unwrap_or_default();
            let prog = if !container.is_empty() {
                container
            } else {
                program
            };
            let kind = if !published.contains_key(&key) && !prog.is_empty() {
                "yours"
            } else if published.contains_key(&key) {
                "container"
            } else {
                "system"
            };
            ports.push(PortInfo {
                port,
                protocol: proto.to_string(),
                local: loopback,
                program: prog,
                kind: kind.into(),
            });
        }
    }
    let order = |k: &str| match k {
        "yours" => 0,
        "container" => 1,
        _ => 2,
    };
    ports.sort_by(|a, b| {
        order(&a.kind)
            .cmp(&order(&b.kind))
            .then(a.port.cmp(&b.port))
    });
    ports
}

fn extract_users(line: &str) -> String {
    if let Some(pos) = line.find("users:((") {
        let rest = &line[pos + 8..];
        if let Some(end) = rest.find('"') {
            return rest[..end].to_string();
        }
    }
    String::new()
}

// ─────────────────────────────────────────────────────────────── DDC monitors (COSMIC)

pub fn refresh_monitors_async(tx: Sender<Ev>) {
    std::thread::spawn(move || {
        if sys::desktop_kind() == "kde" || !sys::has_program("ddcutil") {
            return;
        }
        let out = Command::new("ddcutil")
            .args(["detect", "--terse"])
            .stderr(Stdio::null())
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default();
        let mut found: Vec<(i32, String)> = Vec::new();
        let mut bus: Option<i32> = None;
        let mut label = String::new();
        let mut valid = false;
        let flush = |bus: Option<i32>, label: &str, valid: bool, found: &mut Vec<(i32, String)>| {
            if valid {
                if let Some(b) = bus {
                    found.push((b, label.to_string()));
                }
            }
        };
        for raw in out.lines() {
            let line = raw.trim();
            if line.starts_with("Display ") {
                flush(bus, &label, valid, &mut found);
                valid = true;
                bus = None;
                label.clear();
            } else if line.starts_with("Invalid display") {
                flush(bus, &label, valid, &mut found);
                valid = false;
            } else if let Some(v) = line.strip_prefix("I2C bus:") {
                bus = v.trim().rsplit_once('/').and_then(|(_, n)| n.parse().ok());
            } else if let Some(v) = line.strip_prefix("Monitor:") {
                let parts: Vec<&str> = v.trim().split(':').collect();
                let model = parts.get(1).map(|s| s.trim()).unwrap_or("");
                label = if model.is_empty() {
                    parts.first().map(|s| s.trim()).unwrap_or("").to_string()
                } else {
                    model.to_string()
                };
            }
        }
        flush(bus, &label, valid, &mut found);
        let mut monitors = Vec::new();
        for (bus, label) in found {
            let out = Command::new("ddcutil")
                .args(["--bus", &bus.to_string(), "getvcp", "10", "--terse"])
                .stderr(Stdio::null())
                .output()
                .ok()
                .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
                .unwrap_or_default();
            for line in out.lines() {
                if let Some(rest) = line.trim().strip_prefix("VCP 10 C ") {
                    let nums: Vec<i32> = rest
                        .split_whitespace()
                        .filter_map(|n| n.parse().ok())
                        .collect();
                    if nums.len() >= 2 && nums[1] > 0 {
                        monitors.push(sys::Monitor {
                            name: format!("ddc:{bus}"),
                            label: label.clone(),
                            internal: false,
                            brightness: nums[0],
                            max: nums[1],
                        });
                    }
                }
            }
        }
        let _ = tx.send(Ev::Ddc(monitors));
    });
}

// ─────────────────────────────────────────────────────────────── demo data

pub fn demo_handheld() -> (
    Device,
    Battery,
    PowerState,
    DisplayState,
    Biometrics,
    ShieldState,
) {
    let device = Device {
        model: "ASUS ROG Ally X".into(),
        kind: "handheld".into(),
        type_label: "Handheld".into(),
        handheld_family: "ally".into(),
        vendor: "ASUSTeK".into(),
        cpu: "AMD Ryzen Z1 Extreme".into(),
        cores: 8,
        threads: 16,
        memory: 25_769_803_776.0,
        gpus: vec![sys::Gpu {
            name: "AMD Radeon 780M".into(),
            driver: "amdgpu".into(),
            primary: true,
        }],
        bios: "RC72LA.309".into(),
        os: "Asima OS 2026.11.15.1".into(),
        kernel: "Linux 7.3.4-arch1-1".into(),
        storage: "1 TB NVMe SSD".into(),
        screen: "7″ · 1920 × 1080 · 120 Hz".into(),
        wireless: "Wi-Fi 6E · Bluetooth 5.3".into(),
    };
    let battery = Battery {
        present: true,
        percent: 78,
        status: "Discharging".into(),
        time_text: "3 h 10 min left".into(),
        power_w: 14.2,
        health: 96,
        cycles: 142.0,
        design_wh: 80.0,
        full_wh: 76.8,
    };
    let power = PowerState {
        available: true,
        profile: "balanced".into(),
        service: String::new(),
        path: String::new(),
        wake: vec![
            sys::WakeEntry {
                title: "Power button".into(),
                detail: "12 times this week".into(),
            },
            sys::WakeEntry {
                title: "DualSense Wireless Controller".into(),
                detail: "Twice this week".into(),
            },
        ],
    };
    let display = DisplayState {
        rgb_lights: 2,
        kbd_available: false,
        kbd_level: 0,
        kbd_max: 3,
        monitors: vec![
            sys::Monitor {
                name: "display0".into(),
                label: "Built-in Screen".into(),
                internal: true,
                brightness: 70,
                max: 100,
            },
            sys::Monitor {
                name: "display1".into(),
                label: "DELL U2723QE".into(),
                internal: false,
                brightness: 45,
                max: 100,
            },
        ],
        searching: false,
    };
    let biometrics = Biometrics {
        use_login: true,
        use_unlock: true,
        use_webcam: false,
    };
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0);
    let shield = ShieldState {
        managed: true,
        zone: "home".into(),
        kill_switch: false,
        available: true,
        networks: vec![sys::ShieldNetwork {
            uuid: "8c1f0a52-demo".into(),
            name: "Home Wi-Fi".into(),
            kind: "wifi".into(),
            device: "wlan0".into(),
            zone: "home".into(),
            own: true,
        }],
        remembered: vec![
            sys::Remembered {
                uuid: "51d2e9b0-demo".into(),
                name: "Café Lumen".into(),
                zone: "public".into(),
            },
            sys::Remembered {
                uuid: "e07a4c13-demo".into(),
                name: "Office".into(),
                zone: "developer".into(),
            },
        ],
        vpn: Vec::new(),
        stopped: Some(37),
        since: now - 2.0 * 3600.0,
    };
    (device, battery, power, display, biometrics, shield)
}

pub fn demo_laptop() -> (Device, Battery, PowerState, DisplayState) {
    let device = Device {
        model: "Lenovo ThinkPad X1 Carbon Gen 13".into(),
        kind: "laptop".into(),
        type_label: "Laptop".into(),
        handheld_family: String::new(),
        vendor: "LENOVO".into(),
        cpu: "Intel Core Ultra 7 258V".into(),
        cores: 8,
        threads: 8,
        memory: 34_359_738_368.0,
        gpus: vec![sys::Gpu {
            name: "Intel Arc 140V".into(),
            driver: "xe".into(),
            primary: true,
        }],
        bios: "N4AET52W".into(),
        os: "Asima OS 2026.11.15.1".into(),
        kernel: "Linux 7.3.4-arch1-1".into(),
        storage: "1 TB NVMe SSD".into(),
        screen: "14″ · 2880 × 1800 · 120 Hz".into(),
        wireless: "Wi-Fi 7 · Bluetooth 5.4".into(),
    };
    let battery = Battery {
        present: true,
        percent: 64,
        status: "Discharging".into(),
        time_text: "9 h 40 min left".into(),
        power_w: 5.1,
        health: 98,
        cycles: 61.0,
        design_wh: 57.0,
        full_wh: 55.9,
    };
    let power = PowerState {
        available: true,
        profile: "balanced".into(),
        service: String::new(),
        path: String::new(),
        wake: vec![
            sys::WakeEntry {
                title: "Lid opened".into(),
                detail: "23 times this week".into(),
            },
            sys::WakeEntry {
                title: "USB-C dock".into(),
                detail: "Twice this week".into(),
            },
        ],
    };
    let display = DisplayState {
        rgb_lights: 0,
        kbd_available: true,
        kbd_level: 1,
        kbd_max: 2,
        monitors: vec![sys::Monitor {
            name: "display0".into(),
            label: "Built-in Screen".into(),
            internal: true,
            brightness: 60,
            max: 100,
        }],
        searching: false,
    };
    (device, battery, power, display)
}

pub fn demo_maint_status() -> Value {
    let mut health_checks = Vec::new();
    for (title, detail, tone, value, icon) in [
        (
            "System files",
            "Verified by dm-verity every time they are read",
            "ok",
            "Verified",
            "kt-check-data",
        ),
        (
            "Last boot",
            "2026.11.15.1 started on the first try",
            "ok",
            "Good",
            "system-reboot",
        ),
        (
            "Disk check",
            "Weekly scrub · last run Sunday · 0 errors",
            "ok",
            "No errors",
            "drive-harddisk-symbolic",
        ),
        (
            "Free space",
            "687 GB free · 2 GB emergency reserve intact",
            "ok",
            "Plenty",
            "folder-open",
        ),
        (
            "SSD wear",
            "12.4 TB written · 4% of rated life used",
            "ok",
            "4%",
            "speedometer",
        ),
        (
            "Memory guard",
            "Keeps the desktop responsive under heavy load",
            "ok",
            "Active",
            "system-run",
        ),
        (
            "Failed boots",
            "None recorded since 1 Nov",
            "ok",
            "None",
            "task-complete",
        ),
    ] {
        health_checks.push(
            json!({"title": title, "detail": detail, "tone": tone, "value": value, "icon": icon}),
        );
    }
    let snapshots = json!([
        {"id": "home/2026-11-17-0300", "when": "Today, 03:00", "kind": "daily", "label": "Daily snapshot", "size": 0.212e9},
        {"id": "home/2026-11-16-0300", "when": "Yesterday, 03:00", "kind": "daily", "label": "Daily snapshot", "size": 0.198e9},
        {"id": "update/2026.11.15.1", "keep": true, "when": "15 Nov, 08:41", "kind": "update", "label": "Before updating to 2026.11.15.1", "size": 0.96e9},
        {"id": "home/2026-11-14-0300", "when": "14 Nov, 03:00", "kind": "daily", "label": "Daily snapshot", "size": 0.31e9},
        {"id": "home/2026-11-13-0300", "when": "13 Nov, 03:00", "kind": "daily", "label": "Daily snapshot", "size": 0.27e9},
        {"id": "update/2026.11.01.2", "when": "1 Nov, 19:20", "kind": "update", "label": "Before updating to 2026.11.01.2", "size": 0.88e9}
    ]);
    let security = json!({
        "managed": true, "secureBoot": "on", "keyApproved": true, "keyPending": false, "pendingCode": "",
        "encrypted": true, "tpm": true, "tpmEnrolled": true, "tpmPin": false, "tpmKnown": true, "tpmTier": "4+7+11",
        "lockdown": "integrity", "verity": true,
        "lsms": ["capability", "landlock", "lockdown", "yama", "apparmor", "bpf"]
    });
    let versions = json!([
        {"version": "2026.11.15.1", "running": true, "image": true, "role": "current", "bootable": true, "blessed": true, "size": 4.9e9, "installed": 1794736800},
        {"version": "2026.11.01.2", "running": false, "image": true, "role": "backup", "bootable": true, "blessed": true, "size": 4.8e9, "installed": 1793527200}
    ]);
    json!({
        "version": "2026.11.15.1",
        "displayVersion": "2026.11.15.1",
        "settingsBehind": "",
        "windows": [],
        "storage": {"total": 1000.2e9, "free": 687.6e9, "used": 312.6e9, "os": 9.7e9, "snapshots": 6.2e9, "reserve": 2.147e9, "reserveOk": true, "device": "Samsung 990 PRO · 1 TB NVMe"},
        "security": security,
        "snapshots": snapshots,
        "snapshotSchedule": "daily",
        "window": {"window": "night"},
        "rescueStick": {"device": "", "state": "", "error": ""},
        "crashes": [],
        "rescue": true,
        "menuShown": false,
        "startOrder": ["current", "backup", "rescue"],
        "reset": {"prepared": false, "recoveryKey": "", "scheduled": false},
        "versions": versions,
        "unfinished": null,
        "settingsRollback": "",
        "startupKeyboard": "us",
        "health": health_checks
    })
}

pub fn demo_crashes() -> Vec<Value> {
    vec![
        json!({"kind": "start", "title": "Asima OS 2026.11.17.1 didn't start properly", "detail": "The login screen did not start", "when": "17 Nov, 08:12", "log": "", "resolved": false}),
        json!({"kind": "crash", "title": "The system stopped with an error", "detail": "The kernel's last messages were kept", "when": "2 Nov, 22:47", "log": "BUG: kernel NULL pointer dereference, address: 0000000000000008\nRIP: 0010:example_driver_irq+0x1c/0x90 [example]\nKernel panic - not syncing: Fatal exception in interrupt", "resolved": true}),
    ]
}

pub fn demo_changes() -> Vec<Value> {
    vec![
        json!({"path": "/etc/hostname", "kind": "modified", "diff": "--- factory/etc/hostname\n+++ /etc/hostname\n@@ -1 +1 @@\n-asimaos\n+ally-x"}),
        json!({"path": "/etc/locale.conf", "kind": "modified", "diff": "--- factory/etc/locale.conf\n+++ /etc/locale.conf\n@@ -1 +1 @@\n-LANG=C.UTF-8\n+LANG=en_IN.UTF-8"}),
        json!({"path": "/etc/vconsole.conf", "kind": "modified", "newDefault": true, "diff": "--- factory/etc/vconsole.conf\n+++ /etc/vconsole.conf\n@@ -1 +1,3 @@\n KEYMAP=us\n+XKBLAYOUT=in\n+XKBVARIANT=eng"}),
        json!({"path": "/etc/asimaos/install.conf", "kind": "added", "diff": "--- /dev/null\n+++ /etc/asimaos/install.conf\n@@ -0,0 +1,3 @@\n+# Written by the Asima OS Installer.\n+INSTALLED_VERSION=2026.11.15.1\n+TPM_ENROLL=yes"}),
        json!({"path": "/etc/NetworkManager/system-connections/Home Wi-Fi.nmconnection", "kind": "added", "secret": true, "diff": ""}),
        json!({"path": "/etc/ssh/sshd_config.d/50-asimaos.conf", "kind": "deleted", "diff": "--- factory/etc/ssh/sshd_config.d/50-asimaos.conf\n+++ (removed)\n@@ -1,2 +0,0 @@\n-PasswordAuthentication no\n-KbdInteractiveAuthentication no"}),
    ]
}

pub fn demo_rescue_sticks() -> Value {
    json!({"available": true, "sticks": [{"path": "/dev/sdb", "name": "SanDisk Ultra", "size": 32.0e9, "mounted": false}], "looking": false, "last": null})
}

pub fn demo_disks() -> Vec<Value> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as f64)
        .unwrap_or(0.0);
    let mut wear = Vec::new();
    for week in (0..=60).step_by(4) {
        wear.push(
            json!({"t": now - (60 - week) as f64 * 7.0 * 86400.0, "v": 2.0 + week as f64 / 30.0}),
        );
    }
    vec![json!({
        "device": "/dev/nvme0n1", "model": "Samsung SSD 990 PRO 1TB", "kind": "ssd", "used": 4, "written": 12.4e12,
        "errors": 0, "newErrors": 0, "since": "1 Oct 2025", "passed": true, "wear": wear, "yearsLeft": 58
    })]
}

pub fn demo_start_time() -> Value {
    json!({"total": 21.4,
        "phases": [{"id": "firmware", "seconds": 6.2}, {"id": "loader", "seconds": 1.1}, {"id": "kernel", "seconds": 1.4}, {"id": "initrd", "seconds": 5.9}, {"id": "userspace", "seconds": 6.8}],
        "slowest": [{"name": "NetworkManager-wait-online.service", "seconds": 3.9}, {"name": "asimaos-quirks.service", "seconds": 1.2}, {"name": "systemd-udev-settle.service", "seconds": 0.9}, {"name": "plasmalogin.service", "seconds": 0.6}]
    })
}

pub fn demo_timers() -> Vec<Value> {
    vec![
        json!({"id": "snapshot", "title": "Snapshot of your files", "every": "Every day", "last": "Today, 03:12", "next": "Tomorrow, 03:05"}),
        json!({"id": "scrub", "title": "Disk check (scrub)", "every": "Every week", "last": "Monday, 02:00 · no errors", "next": "Next Monday"}),
        json!({"id": "balance", "title": "Free-space balance", "every": "Every month", "last": "1 Nov", "next": "1 Dec"}),
        json!({"id": "ssd-audit", "title": "Disk health log", "every": "Every week", "last": "Monday, 02:40", "next": "Next Monday"}),
        json!({"id": "fstrim", "title": "TRIM for SSDs", "every": "Every week", "last": "Monday, 00:10", "next": "Next Monday"}),
    ]
}

pub fn demo_host_storage() -> Value {
    let gb = |n: f64| n * 1e9;
    json!({"available": true, "counted": true, "areas": [
        {"id": "containers:asha", "person": "asha", "separate": true, "used": gb(14.2), "limit": 40.0e9},
        {"id": "vm:asha", "person": "asha", "separate": true, "used": gb(48.3), "limit": 120.0e9},
        {"id": "nix", "person": null, "separate": true, "used": gb(6.4), "limit": null},
        {"id": "containers", "person": null, "separate": true, "used": gb(0.2), "limit": null},
        {"id": "vm", "person": null, "separate": true, "used": 0.0, "limit": null}
    ]})
}

pub fn demo_ports() -> Vec<PortInfo> {
    vec![
        PortInfo {
            port: 5173,
            protocol: "tcp".into(),
            local: true,
            program: "node".into(),
            kind: "yours".into(),
        },
        PortInfo {
            port: 8888,
            protocol: "tcp".into(),
            local: true,
            program: "jupyter-lab".into(),
            kind: "yours".into(),
        },
        PortInfo {
            port: 5432,
            protocol: "tcp".into(),
            local: false,
            program: "postgres-dev".into(),
            kind: "container".into(),
        },
        PortInfo {
            port: 631,
            protocol: "tcp".into(),
            local: true,
            program: String::new(),
            kind: "system".into(),
        },
        PortInfo {
            port: 5353,
            protocol: "udp".into(),
            local: false,
            program: String::new(),
            kind: "system".into(),
        },
    ]
}

pub fn demo_battery_history() -> Vec<(f64, f64, i64)> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as f64)
        .unwrap_or(0.0);
    let mut out = Vec::new();
    for month in 0..=12 {
        out.push((
            now - (12 - month) as f64 * 30.0 * 86400.0,
            100.0
                - month as f64 * 0.32
                - if month > 7 {
                    (month - 7) as f64 * 0.25
                } else {
                    0.0
                },
            11 * month as i64,
        ));
    }
    out
}

#[allow(dead_code)]
fn _hash_marker(_: &HashMap<String, String>) {}

// ─────────────────────────────────────────────────────────────── more background reads

fn short_date(secs: i64) -> String {
    if secs <= 0 {
        return String::new();
    }
    unsafe {
        let t = secs as libc::time_t;
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&t, &mut tm).is_null() {
            return String::new();
        }
        let mut buf = [0i8; 64];
        let fmt = b"%Y-%m-%d %H:%M\0";
        let n = libc::strftime(buf.as_mut_ptr(), buf.len(), fmt.as_ptr() as *const i8, &tm);
        if n == 0 {
            return String::new();
        }
        let bytes: Vec<u8> = buf[..n].iter().map(|&c| c as u8).collect();
        String::from_utf8_lossy(&bytes).into_owned()
    }
}

pub fn request_health_extras(tx: Sender<Ev>) {
    std::thread::spawn(move || {
        let state = "/var/lib/asimaos/maintenance/";
        let mut disks = Vec::new();
        if let Ok(text) = std::fs::read_to_string(format!("{state}ssd.json")) {
            if let Ok(v) = serde_json::from_str::<Value>(&text) {
                for d in v["disks"].as_array().into_iter().flatten() {
                    let since = d["since"].as_str().unwrap_or("");
                    disks.push(json!({
                        "device": d["device"].as_str().unwrap_or(""), "model": d["model"].as_str().unwrap_or(""),
                        "kind": d["kind"].as_str().unwrap_or("ssd"), "used": d["percentageUsed"].as_i64().unwrap_or(0),
                        "written": d["bytesWritten"].as_f64().unwrap_or(0.0), "errors": d["errors"].as_i64().unwrap_or(0),
                        "newErrors": (d["errors"].as_i64().unwrap_or(0) - d["errorsFirst"].as_i64().unwrap_or(0)).max(0),
                        "since": since, "passed": d["passed"].as_bool().unwrap_or(true),
                        "wear": [], "yearsLeft": -1.0
                    }));
                }
            }
        }
        let out = Command::new("systemd-analyze")
            .args(["time", "--no-pager"])
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default();
        let mut phases = Vec::new();
        let mut total = 0.0;
        if let Some(line) = out.lines().next() {
            let mut rest = line;
            while let Some(p) = rest.find('(') {
                let inside = &rest[p + 1..];
                let Some(end) = inside.find(')') else { break };
                let id = inside[..end].to_string();
                let before = rest[..p].trim_end();
                let mut secs = 0.0;
                for tok in before.split(" + ") {
                    secs += parse_span(tok.trim());
                }
                if !id.is_empty() && id.chars().all(|c| c.is_alphabetic()) {
                    phases.push(json!({"id": id, "seconds": secs}));
                    total += secs;
                }
                rest = &inside[end + 1..];
            }
        }
        let blame = Command::new("systemd-analyze")
            .args(["blame", "--no-pager"])
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default();
        let mut slowest = Vec::new();
        for line in blame.lines().filter(|l| !l.trim().is_empty()).take(6) {
            let l = line.trim();
            if let Some((span, unit)) = l.rsplit_once(' ') {
                slowest.push(json!({"name": unit, "seconds": parse_span(span)}));
            }
        }
        let timers_out = Command::new("systemctl")
            .args(["list-timers", "--all", "--json=short", "--no-pager"])
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default();
        let list: Value = serde_json::from_str(&timers_out).unwrap_or(Value::Array(Vec::new()));
        let known = [
            ("snapshot", "Snapshot of your files", "Every day"),
            ("scrub", "Disk check (scrub)", "Every week, on the charger"),
            (
                "balance",
                "Free-space balance",
                "Every month, on the charger",
            ),
            ("ssd-audit", "Disk health log", "Every week"),
        ];
        let mut timers = Vec::new();
        let find = |unit: &str| -> Value {
            list.as_array()
                .into_iter()
                .flatten()
                .find(|t| t["unit"].as_str() == Some(unit))
                .cloned()
                .unwrap_or(Value::Null)
        };
        let when = |v: &Value| short_date((v.as_f64().unwrap_or(0.0) / 1e6) as i64);
        for (id, title, every) in known {
            let t = find(&format!("asimaos-{id}.timer"));
            timers.push(json!({"id": id, "title": title, "every": every, "last": when(&t["last"]), "next": when(&t["next"])}));
        }
        let trim = find("fstrim.timer");
        timers.push(json!({"id": "fstrim", "title": "TRIM for SSDs", "every": "Every week", "last": when(&trim["last"]), "next": when(&trim["next"])}));
        let start_time = json!({"total": total, "phases": phases, "slowest": slowest});
        let _ = tx.send(Ev::HealthExtras {
            disks,
            start_time,
            timers,
        });
    });
}

fn parse_span(s: &str) -> f64 {
    let mut total = 0.0;
    let mut num = String::new();
    let mut unit = String::new();
    for c in s.chars() {
        if c.is_ascii_digit() || c == '.' {
            if !unit.is_empty() {
                total += span_value(&num, &unit);
                num.clear();
                unit.clear();
            }
            num.push(c);
        } else if c.is_alphabetic() {
            unit.push(c);
        } else if !num.is_empty() && !unit.is_empty() {
            total += span_value(&num, &unit);
            num.clear();
            unit.clear();
        }
    }
    if !num.is_empty() && !unit.is_empty() {
        total += span_value(&num, &unit);
    }
    total
}

fn span_value(num: &str, unit: &str) -> f64 {
    let v: f64 = num.parse().unwrap_or(0.0);
    match unit {
        "h" => v * 3600.0,
        "min" => v * 60.0,
        "ms" => v / 1000.0,
        "us" => v / 1e6,
        _ => v,
    }
}

pub fn request_ports(tx: Sender<Ev>) {
    std::thread::spawn(move || {
        let _ = tx.send(Ev::Ports(read_ports()));
    });
}

pub fn find_on_network_async(tx: Sender<Ev>) {
    std::thread::spawn(move || {
        let out = Command::new("avahi-browse")
            .args(["-rtpk", "_asimaos-update._tcp"])
            .stderr(Stdio::null())
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default();
        let mut found = Vec::new();
        let mut seen = HashSet::new();
        for line in out.lines() {
            let f: Vec<&str> = line.split(';').collect();
            if f.len() < 10 || f[0] != "=" || f[2] != "IPv4" {
                continue;
            }
            let tail = f[9..].join(";");
            let mut version = String::new();
            let mut file = String::new();
            for part in tail.split('"') {
                if let Some(v) = part.strip_prefix("version=") {
                    version = v.to_string();
                } else if let Some(v) = part.strip_prefix("file=") {
                    file = v.to_string();
                }
            }
            let file_name = file.rsplit('/').next().unwrap_or("").to_string();
            if file_name.is_empty() || !file_name.ends_with(".aosupd") {
                continue;
            }
            let url = format!("http://{}:{}/{}", f[7], f[8], file_name);
            if !seen.insert(url.clone()) {
                continue;
            }
            let name = f[3].replace("\\032", " ");
            found.push(json!({"name": name, "version": version, "url": url, "file": file_name}));
        }
        let _ = tx.send(Ev::Network(json!({"looking": false, "found": found})));
    });
}

pub fn download_network_async(tx: Sender<Ev>, url: String, file: String) {
    if file.is_empty()
        || !file.ends_with(".aosupd")
        || !file
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
    {
        return;
    }
    std::thread::spawn(move || {
        let dir = std::env::var("XDG_DOWNLOAD_DIR")
            .or_else(|_| {
                let p = format!("{}/Downloads", std::env::var("HOME").unwrap_or_default());
                if std::path::Path::new(&p).is_dir() {
                    Ok(p)
                } else {
                    Err(())
                }
            })
            .unwrap_or_else(|_| std::env::var("HOME").unwrap_or_default());
        let target = format!("{dir}/{file}");
        let ok = Command::new("curl")
            .args(["-fsSL", "-o", &target, &url])
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        let _ = tx.send(Ev::Network(json!({"downloading": -1.0})));
        if ok {
            if Command::new("asimaos-updater")
                .arg(&target)
                .spawn()
                .is_err()
            {
                let _ = tx.send(Ev::Toast(
                    "Saved in Downloads: open it with Asima Updater.".into(),
                    "info".into(),
                ));
            }
        } else {
            let _ = tx.send(Ev::Toast(
                "The download from the other computer stopped. Try again.".into(),
                "warn".into(),
            ));
        }
    });
}

pub fn restore_snapshot_items(tx: Sender<Ev>, items: Vec<String>) {
    std::thread::spawn(move || {
        let home = std::env::var("HOME").unwrap_or_default();
        let mut failed = 0;
        let mut n = 0;
        for src in &items {
            let Some(rest) = src
                .strip_prefix("/home/.snapshots/")
                .and_then(|r| r.split_once('/').map(|(_, r2)| r2))
                .and_then(|r| r.split_once('/').map(|(_, r2)| r2))
            else {
                continue;
            };
            let mut target = format!("{home}/{rest}");
            if std::path::Path::new(&target).exists() {
                let stamp = src
                    .strip_prefix("/home/.snapshots/")
                    .and_then(|r| r.split('/').next())
                    .unwrap_or("snapshot");
                target = format!("{home}/{rest} (from {stamp})");
            }
            n += 1;
            if let Some(parent) = std::path::Path::new(&target).parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let ok = if std::path::Path::new(src).is_dir() {
                copy_dir(src, &target)
            } else {
                std::fs::copy(src, &target).is_ok()
            };
            if !ok {
                failed += 1;
            }
        }
        if failed > 0 {
            let _ = tx.send(Ev::Toast(
                format!("{failed} item(s) couldn't be copied back completely."),
                "warn".into(),
            ));
        } else {
            let _ = tx.send(Ev::Toast(
                format!("{n} item(s) copied back to your home folder. Files there now are kept."),
                "ok".into(),
            ));
        }
    });
}

fn copy_dir(from: &str, to: &str) -> bool {
    let mut ok = std::fs::create_dir_all(to).is_ok();
    let Ok(rd) = std::fs::read_dir(from) else {
        return false;
    };
    for e in rd.flatten() {
        let src = e.path();
        let name = e.file_name();
        let dst = std::path::Path::new(to).join(name);
        if src.is_dir() {
            ok &= copy_dir(&src.to_string_lossy(), &dst.to_string_lossy());
        } else if src.is_symlink() {
            if let Ok(target) = std::fs::read_link(&src) {
                ok &= std::os::unix::fs::symlink(target, &dst).is_ok();
            }
        } else {
            ok &= std::fs::copy(&src, &dst).is_ok();
        }
    }
    ok
}

//! D-Bus clients for asimaos-managerd (Manager1) and asimaos-maintenanced (Maintenance1), plus
//! the face service (Face1). Calls run on worker threads so polkit prompts don't block the UI.

use serde_json::Value;

fn services_bus() -> bool {
    std::env::var("ASIMAOS_SERVICES_BUS")
        .map(|v| v == "session")
        .unwrap_or(false)
}

pub(crate) fn connection() -> Result<zbus::blocking::Connection, String> {
    let builder = if services_bus() {
        zbus::blocking::connection::Builder::session()
    } else {
        zbus::blocking::connection::Builder::system()
    }
    .map_err(|e| e.to_string())?;
    builder
        .method_timeout(std::time::Duration::from_secs(600))
        .build()
        .map_err(|e| e.to_string())
}

fn reply_json(reply: &zbus::Message) -> Value {
    let body = reply.body();
    if let Ok(s) = body.deserialize::<String>() {
        return Value::String(s);
    }
    if let Ok(n) = body.deserialize::<u32>() {
        return Value::Number(n.into());
    }
    if let Ok(a) = body.deserialize::<Vec<String>>() {
        return Value::Array(a.into_iter().map(Value::String).collect());
    }
    if let Ok(b) = body.deserialize::<bool>() {
        return Value::Bool(b);
    }
    Value::Null
}

fn friendly(e: &zbus::Error) -> String {
    let s = e.to_string();
    let lower = s.to_lowercase();
    if lower.contains("accessdenied")
        || lower.contains("not authorized")
        || lower.contains("permission")
    {
        "Not changed: permission wasn't given.".into()
    } else {
        s
    }
}

pub enum MArgs {
    None,
    S(String),
    SS(String, String),
    Sss(String, String, String),
    B(bool),
    SB(String, bool),
    SU64(String, u64),
    AS(Vec<String>),
}

pub fn call_maintenance(method: &str, args: MArgs) -> Result<Value, String> {
    let conn = connection()?;
    let proxy = zbus::blocking::Proxy::new(
        &conn,
        "io.github.asimaos.Maintenance1",
        "/io/github/asimaos/Maintenance1",
        "io.github.asimaos.Maintenance1",
    )
    .map_err(|e| e.to_string())?;
    let reply = match args {
        MArgs::None => proxy.call_method(method, &()),
        MArgs::S(a) => proxy.call_method(method, &(a,)),
        MArgs::SS(a, b) => proxy.call_method(method, &(a, b)),
        MArgs::Sss(a, b, c) => proxy.call_method(method, &(a, b, c)),
        MArgs::B(a) => proxy.call_method(method, &(a,)),
        MArgs::SB(a, b) => proxy.call_method(method, &(a, b)),
        MArgs::SU64(a, b) => proxy.call_method(method, &(a, b)),
        MArgs::AS(list) => proxy.call_method(method, &(list,)),
    };
    match reply {
        Ok(r) => Ok(reply_json(&r)),
        Err(e) => Err(friendly(&e)),
    }
}

pub fn manager_status() -> Result<Value, String> {
    let conn = connection()?;
    let proxy = zbus::blocking::Proxy::new(
        &conn,
        "io.github.asimaos.Manager1",
        "/io/github/asimaos/Manager1",
        "io.github.asimaos.Manager1",
    )
    .map_err(|e| e.to_string())?;
    let reply = proxy.call_method("Status", &()).map_err(|e| friendly(&e))?;
    let text: String = reply.body().deserialize().map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

pub fn manager_set_bool(area: &str, key: &str, on: bool) -> Result<(), String> {
    let conn = connection()?;
    let proxy = zbus::blocking::Proxy::new(
        &conn,
        "io.github.asimaos.Manager1",
        "/io/github/asimaos/Manager1",
        "io.github.asimaos.Manager1",
    )
    .map_err(|e| e.to_string())?;
    let v = zbus::zvariant::Value::from(on);
    proxy
        .call_method("Set", &(area, key, v))
        .map(|_| ())
        .map_err(|e| friendly(&e))
}

pub fn manager_set_shield(key: &str, value: &str) -> Result<(), String> {
    let conn = connection()?;
    let proxy = zbus::blocking::Proxy::new(
        &conn,
        "io.github.asimaos.Manager1",
        "/io/github/asimaos/Manager1",
        "io.github.asimaos.Manager1",
    )
    .map_err(|e| e.to_string())?;
    if key == "killSwitch" {
        let on = value == "true";
        let v = zbus::zvariant::Value::from(on);
        proxy
            .call_method("SetShield", &(key, v))
            .map(|_| ())
            .map_err(|e| friendly(&e))
    } else {
        let v = zbus::zvariant::Value::from(value);
        proxy
            .call_method("SetShield", &(key, v))
            .map(|_| ())
            .map_err(|e| friendly(&e))
    }
}

/// The face service's bus (system, or session in tests).
pub(crate) fn face_connection() -> Result<zbus::blocking::Connection, String> {
    connection()
}

//! The client of `asimaos-gamingd` (`io.github.asimaos.Gaming1`): Status JSON and Set calls.
//! Calls run on a worker thread in the app so a polkit prompt never blocks the window.

const DEST: &str = "io.github.asimaos.Gaming1";
const PATH: &str = "/io/github/asimaos/Gaming1";

#[derive(Debug, Clone)]
pub enum ServiceValue {
    Bool(bool),
    Int(i32),
    Str(String),
}

fn connection() -> Result<zbus::blocking::Connection, String> {
    crate::sys::bus_connection()
        .ok_or_else(|| "The Asima Gaming service isn't reachable.".to_string())
}

/// A message for people when a service call failed (ServiceClient::failed in the Qt app).
pub fn friendly_error(e: &dyn std::fmt::Display) -> String {
    let s = e.to_string();
    let lower = s.to_lowercase();
    if lower.contains("accessdenied")
        || lower.contains("not authorized")
        || lower.contains("permission")
    {
        "Not changed: permission wasn't given.".to_string()
    } else {
        s
    }
}

pub fn status() -> Result<serde_json::Value, String> {
    let conn = connection()?;
    let proxy = zbus::blocking::Proxy::new(&conn, DEST, PATH, DEST).map_err(|e| e.to_string())?;
    let reply = proxy
        .call_method("Status", &())
        .map_err(|e| friendly_error(&e))?;
    let text: String = reply.body().deserialize().map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

pub fn set(area: &str, key: &str, value: &ServiceValue) -> Result<(), String> {
    let conn = connection()?;
    let proxy = zbus::blocking::Proxy::new(&conn, DEST, PATH, DEST).map_err(|e| e.to_string())?;
    let result = match value {
        ServiceValue::Bool(v) => {
            let zv = zbus::zvariant::Value::from(*v);
            proxy.call_method("Set", &(area, key, zv))
        }
        ServiceValue::Int(v) => {
            let zv = zbus::zvariant::Value::from(*v);
            proxy.call_method("Set", &(area, key, zv))
        }
        ServiceValue::Str(v) => {
            let zv = zbus::zvariant::Value::from(v.as_str());
            proxy.call_method("Set", &(area, key, zv))
        }
    };
    result.map(|_| ()).map_err(|e| friendly_error(&e))
}

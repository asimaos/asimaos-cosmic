//! Asima OS system services on the system bus (tests use the session bus with
//! ASIMAOS_SERVICES_BUS=session): status and actions that need root.

pub fn service_conn() -> Option<zbus::blocking::Connection> {
    let session = std::env::var("ASIMAOS_SERVICES_BUS")
        .map(|v| v == "session")
        .unwrap_or(false);
    let builder = if session {
        zbus::blocking::connection::Builder::session().ok()?
    } else {
        zbus::blocking::connection::Builder::system().ok()?
    };
    builder
        .method_timeout(std::time::Duration::from_secs(600))
        .build()
        .ok()
}

pub fn service_available(name: &str) -> bool {
    let Some(conn) = service_conn() else {
        return false;
    };
    let member = format!("io.github.asimaos.{name}");
    let path = format!("/io/github/asimaos/{name}");
    let proxy =
        match zbus::blocking::Proxy::new(&conn, member.as_str(), path.as_str(), member.as_str()) {
            Ok(p) => p,
            Err(_) => return false,
        };
    // A Status-like call proves it answers; services expose Status.
    proxy.call_method("Status", &()).is_ok()
}

pub fn call_maintenance(method: &str, arg: Option<&str>) -> Result<String, String> {
    let conn = service_conn()
        .ok_or_else(|| "The Asima OS maintenance service isn't reachable.".to_string())?;
    let proxy = zbus::blocking::Proxy::new(
        &conn,
        "io.github.asimaos.Maintenance1",
        "/io/github/asimaos/Maintenance1",
        "io.github.asimaos.Maintenance1",
    )
    .map_err(|e| e.to_string())?;
    let result = match arg {
        Some(a) => proxy.call_method(method, &(a,)),
        None => proxy.call_method(method, &()),
    };
    match result {
        Ok(reply) => {
            let text: String = reply.body().deserialize().unwrap_or_default();
            Ok(text)
        }
        Err(e) => Err(crate::service_error_text(&e.to_string())),
    }
}

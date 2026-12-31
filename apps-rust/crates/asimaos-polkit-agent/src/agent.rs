//! The session's polkit agent (D37): registers with polkitd (system bus), exports
//! `org.freedesktop.PolicyKit1.AuthenticationAgent` on the session bus, and runs the PAM
//! conversation through `polkit-agent-helper-1` (cookie on stdin, prompts on stdout, the answer on
//! stdin), exactly as libpolkit-agent does. The UI shows the message, identities, password box and
//! the fingerprint/face buttons; a biometric token goes to the helper in place of the password and
//! `pam_asimaos_face.so` (PAM use=admin) hands it to asimaos-faced.

use serde_json::Value;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Stdio};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use zbus::zvariant::{OwnedValue, Value as ZValue};
use zbus::{interface, Connection};

pub const OBJECT_PATH: &str = "/io/github/asimaos/PolicyKit1/AuthenticationAgent";
pub const FACE_SERVICE: &str = "io.github.asimaos.Face1";
pub const FACE_PATH: &str = "/io/github/asimaos/Face1";

/// What the UI needs to know.
#[derive(Debug, Clone, Default)]
pub struct State {
    pub active: bool,
    pub message: String,
    pub action_id: String,
    pub identities: Vec<(String, String)>, // (account, full name)
    pub identity: usize,
    pub prompt: String,
    pub waiting: bool,
    pub error: String,
    pub methods: Vec<String>,
    pub checking: String,
}

/// Commands from the UI to the agent thread.
#[derive(Debug)]
pub enum UiCommand {
    Submit(String),
    Cancel,
    SetIdentity(usize),
    Biometric(String),
}

/// Events from the agent thread to the UI.
#[derive(Debug, Clone)]
pub enum Event {
    Changed(State),
    Submitted,
}

#[derive(Default)]
struct Shared {
    state: State,
    cookie: String,
    pending_token: String,
    helper: Option<Helper>,
}

pub struct Helper {
    child: Child,
    stdin: ChildStdin,
}

pub struct Agent {
    shared: Arc<Mutex<Shared>>,
    tx: Sender<Event>,
    session_conn: Option<Connection>,
    demo: bool,
}

/// The `org.freedesktop.PolicyKit1.AuthenticationAgent` object on the session bus.
struct AgentInterface {
    shared: Arc<Mutex<Shared>>,
    tx: Sender<Event>,
}

fn full_name(account: &str) -> String {
    let Ok(c) = std::ffi::CString::new(account) else {
        return account.to_string();
    };
    unsafe {
        let pw = libc::getpwnam(c.as_ptr());
        if pw.is_null() {
            return account.to_string();
        }
        let gecos = std::ffi::CStr::from_ptr((*pw).pw_gecos).to_string_lossy();
        let first = gecos.split(',').next().unwrap_or("");
        if first.is_empty() {
            account.to_string()
        } else {
            first.to_string()
        }
    }
}

fn push_state(shared: &Arc<Mutex<Shared>>, tx: &Sender<Event>) {
    let state = shared.lock().unwrap().state.clone();
    let _ = tx.send(Event::Changed(state));
}

/// Parses identities from `a(sa{sv})`: ("unix-user:alice" | "unix-user:1000", details).
fn parse_identity(kind: &str, details: &HashMap<String, OwnedValue>) -> Option<String> {
    let _ = details;
    if let Some(v) = kind.strip_prefix("unix-user:") {
        if v.chars().all(|c| c.is_ascii_digit()) {
            let uid = v.parse::<u32>().ok()?;
            let pw = unsafe { libc::getpwuid(uid) };
            if pw.is_null() {
                return Some(v.to_string());
            }
            return Some(
                unsafe { std::ffi::CStr::from_ptr((*pw).pw_name) }
                    .to_string_lossy()
                    .into_owned(),
            );
        }
        return Some(v.to_string());
    }
    None
}

#[interface(name = "org.freedesktop.PolicyKit1.AuthenticationAgent")]
impl AgentInterface {
    #[allow(clippy::too_many_arguments)]
    async fn begin_authentication(
        &self,
        action_id: String,
        message: String,
        _icon_name: String,
        _details: HashMap<String, String>,
        cookie: String,
        identities: Vec<(String, HashMap<String, OwnedValue>)>,
    ) {
        let list: Vec<String> = identities
            .iter()
            .filter_map(|(kind, d)| parse_identity(kind, d))
            .collect();
        if list.is_empty() {
            return;
        }
        let my_account = unsafe {
            let pw = libc::getpwuid(libc::getuid());
            if pw.is_null() {
                String::new()
            } else {
                std::ffi::CStr::from_ptr((*pw).pw_name)
                    .to_string_lossy()
                    .into_owned()
            }
        };
        let identity = list.iter().position(|a| *a == my_account).unwrap_or(0);
        {
            let mut s = self.shared.lock().unwrap();
            if s.state.active {
                return;
            }
            s.cookie = cookie;
            s.state = State {
                active: true,
                message,
                action_id,
                identities: list.iter().map(|a| (a.clone(), full_name(a))).collect(),
                identity,
                prompt: String::new(),
                waiting: false,
                error: String::new(),
                methods: Vec::new(),
                checking: String::new(),
            };
        }
        push_state(&self.shared, &self.tx);
    }

    async fn cancel_authentication(&self, cookie: String) {
        let mut s = self.shared.lock().unwrap();
        if s.cookie == cookie {
            if let Some(h) = s.helper.take() {
                let _ = kill(h);
            }
            s.state.active = false;
            s.state.waiting = false;
            s.state.checking.clear();
            s.pending_token.clear();
        }
        drop(s);
        push_state(&self.shared, &self.tx);
    }
}

fn kill(mut h: Helper) -> std::io::Result<()> {
    let _ = h.child.kill();
    let _ = h.child.wait();
    Ok(())
}

impl Agent {
    pub fn new(demo: bool, tx: Sender<Event>) -> Self {
        Self {
            shared: Arc::new(Mutex::new(Shared {
                state: demo_state(""),
                ..Default::default()
            })),
            tx,
            session_conn: None,
            demo,
        }
    }

    pub fn state(&self) -> State {
        self.shared.lock().unwrap().state.clone()
    }

    /// Registers on the session bus and with polkitd. Returns the session bus connection (kept
    /// alive) or an error when polkit refuses the registration.
    pub async fn register(&mut self) -> Result<(), String> {
        let session = Connection::session().await.map_err(|e| e.to_string())?;
        let iface = AgentInterface {
            shared: self.shared.clone(),
            tx: self.tx.clone(),
        };
        session
            .object_server()
            .at(OBJECT_PATH, iface)
            .await
            .map_err(|e| e.to_string())?;
        self.session_conn = Some(session);
        let system = Connection::system().await.map_err(|e| e.to_string())?;
        let session_id = session_id_of_self(&system).await;
        let mut details: HashMap<&str, ZValue> = HashMap::new();
        details.insert("session-id", ZValue::from(session_id.as_str()));
        let subject = ("unix-session", details);
        let locale = std::env::var("LANG").unwrap_or_else(|_| "en_US.UTF-8".into());
        system
            .call_method(
                Some("org.freedesktop.PolicyKit1"),
                "/org/freedesktop/PolicyKit1/Authority",
                Some("org.freedesktop.PolicyKit1.Authority"),
                "RegisterAuthenticationAgent",
                &(subject, locale.as_str(), OBJECT_PATH),
            )
            .await
            .map_err(|e| match e {
                zbus::Error::MethodError(_, Some(m), _) => m,
                other => other.to_string(),
            })?;
        Ok(())
    }

    /// Handles one UI command.
    pub async fn command(&mut self, cmd: UiCommand) {
        match cmd {
            UiCommand::Submit(answer) => {
                if self.demo {
                    let mut s = self.shared.lock().unwrap();
                    s.state.error = if answer.chars().count() < 4 {
                        "That password wasn't right. Try again.".into()
                    } else {
                        s.state.active = false;
                        String::new()
                    };
                    drop(s);
                    push_state(&self.shared, &self.tx);
                    return;
                }
                let helper = {
                    let mut s = self.shared.lock().unwrap();
                    s.state.waiting = false;
                    s.state.error.clear();
                    s.helper.take()
                };
                if let Some(mut h) = helper {
                    let _ = writeln!(h.stdin, "{answer}");
                    let _ = h.stdin.flush();
                    self.shared.lock().unwrap().helper = Some(h);
                }
                let _ = self.tx.send(Event::Submitted);
                push_state(&self.shared, &self.tx);
            }
            UiCommand::Cancel => {
                if self.demo {
                    let mut s = self.shared.lock().unwrap();
                    s.state.active = false;
                    drop(s);
                    push_state(&self.shared, &self.tx);
                    return;
                }
                let mut s = self.shared.lock().unwrap();
                if let Some(h) = s.helper.take() {
                    let _ = kill(h);
                }
                s.state.active = false;
                s.state.waiting = false;
                s.state.checking.clear();
                s.pending_token.clear();
                drop(s);
                push_state(&self.shared, &self.tx);
            }
            UiCommand::SetIdentity(index) => {
                let mut s = self.shared.lock().unwrap();
                if index >= s.state.identities.len() || index == s.state.identity {
                    return;
                }
                s.state.identity = index;
                s.state.error.clear();
                s.state.prompt.clear();
                s.state.waiting = false;
                s.state.checking.clear();
                s.pending_token.clear();
                if let Some(h) = s.helper.take() {
                    let _ = kill(h);
                }
                drop(s);
                self.start_session();
            }
            UiCommand::Biometric(kind) => {
                if self.demo {
                    let mut s = self.shared.lock().unwrap();
                    if kind == "fingerprint" {
                        s.state.checking = "fingerprint".into();
                    } else {
                        s.state.error = "That wasn't right. Try again.".into();
                    }
                    drop(s);
                    push_state(&self.shared, &self.tx);
                    return;
                }
                self.start_biometric(&kind).await;
            }
        }
    }

    /// Starts a PAM session through polkit-agent-helper-1 for the chosen identity.
    pub fn start_session(&mut self) {
        self.shared.lock().unwrap().state.checking.clear();
        if self.demo {
            return;
        }
        let (cookie, account) = {
            let mut s = self.shared.lock().unwrap();
            let account = s
                .state
                .identities
                .get(s.state.identity)
                .map(|(a, _)| a.clone())
                .unwrap_or_default();
            s.state.waiting = false;
            s.state.prompt.clear();
            (s.cookie.clone(), account)
        };
        if cookie.is_empty() || account.is_empty() {
            return;
        }
        // Username and cookie as argv; prompts on stdout, answers on stdin (the helper protocol,
        // confirmed against polkit 128's polkit-agent-helper-1: argv = [self, user, cookie]).
        let child = std::process::Command::new("/usr/lib/polkit-1/polkit-agent-helper-1")
            .arg(&account)
            .arg(&cookie)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn();
        let Ok(mut child) = child else {
            let mut s = self.shared.lock().unwrap();
            s.state.error = "The password helper could not be started.".into();
            drop(s);
            push_state(&self.shared, &self.tx);
            return;
        };
        let stdin = child.stdin.take().expect("stdin");
        let stdout = child.stdout.take().expect("stdout");
        {
            let mut s = self.shared.lock().unwrap();
            s.helper = Some(Helper { child, stdin });
        }
        let shared = self.shared.clone();
        let tx = self.tx.clone();
        let cookie_copy = cookie.clone();
        std::thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines().map_while(Result::ok) {
                let line = line.trim_end_matches('\n').to_string();
                if line.is_empty() {
                    continue;
                }
                if let Some(text) = line
                    .strip_prefix("PAM_PROMPT_ECHO_OFF ")
                    .or_else(|| line.strip_prefix("PAM_PROMPT_ECHO_ON "))
                {
                    let prompt = strcompress(text);
                    let mut s = shared.lock().unwrap();
                    if s.cookie != cookie_copy {
                        break;
                    }
                    s.state.prompt = prompt;
                    s.state.waiting = true;
                    let token = std::mem::take(&mut s.pending_token);
                    drop(s);
                    push_state(&shared, &tx);
                    if !token.is_empty() {
                        let mut s = shared.lock().unwrap();
                        s.state.waiting = false;
                        if let Some(h) = s.helper.as_mut() {
                            let _ = writeln!(h.stdin, "{token}");
                            let _ = h.stdin.flush();
                        }
                        drop(s);
                        push_state(&shared, &tx);
                    }
                } else if let Some(text) = line.strip_prefix("PAM_ERROR_MSG ") {
                    let msg = strcompress(text);
                    let mut s = shared.lock().unwrap();
                    s.state.error = msg;
                    drop(s);
                    push_state(&shared, &tx);
                } else if let Some(text) = line.strip_prefix("PAM_TEXT_INFO ") {
                    let _ = strcompress(text);
                } else if line.starts_with("SUCCESS") {
                    let mut s = shared.lock().unwrap();
                    if let Some(h) = s.helper.take() {
                        let _ = kill(h);
                    }
                    s.state.active = false;
                    s.state.waiting = false;
                    s.state.checking.clear();
                    s.pending_token.clear();
                    drop(s);
                    push_state(&shared, &tx);
                    return;
                } else if line.starts_with("FAILURE") {
                    let mut s = shared.lock().unwrap();
                    if let Some(h) = s.helper.take() {
                        let _ = kill(h);
                    }
                    s.state.error = "That wasn't right. Try again.".into();
                    s.state.waiting = false;
                    s.state.checking.clear();
                    drop(s);
                    push_state(&shared, &tx);
                    return;
                }
            }
            let mut s = shared.lock().unwrap();
            if let Some(h) = s.helper.take() {
                let _ = kill(h);
            }
            s.state.active = false;
            s.state.waiting = false;
            s.state.checking.clear();
            drop(s);
            push_state(&shared, &tx);
        });
    }

    /// A fingerprint or face check through asimaos-faced (system bus): its one-time token becomes
    /// the response to PAM's password prompt (pam_asimaos_face.so hands it back to the daemon).
    async fn start_biometric(&mut self, kind: &str) {
        let account = {
            let mut s = self.shared.lock().unwrap();
            if !s.state.active || !s.state.checking.is_empty() {
                return;
            }
            let account = s
                .state
                .identities
                .get(s.state.identity)
                .map(|(a, _)| a.clone())
                .unwrap_or_default();
            s.state.checking = kind.to_string();
            s.state.error.clear();
            account
        };
        if account.is_empty() {
            return;
        }
        push_state(&self.shared, &self.tx);
        let token = face_token(kind, &account).await;
        let mut s = self.shared.lock().unwrap();
        if !s.state.active {
            return;
        }
        s.state.checking.clear();
        match token {
            Ok(token) => {
                if s.state.waiting {
                    s.state.waiting = false;
                    if let Some(h) = s.helper.as_mut() {
                        let _ = writeln!(h.stdin, "{token}");
                        let _ = h.stdin.flush();
                    }
                } else {
                    s.pending_token = token;
                }
            }
            Err(message) => s.state.error = message,
        }
        drop(s);
        push_state(&self.shared, &self.tx);
    }

    /// Reads the biometric methods the account has (a finger reader, a face and a camera).
    pub async fn read_methods(&mut self) {
        let account = {
            let s = self.shared.lock().unwrap();
            s.state
                .identities
                .get(s.state.identity)
                .map(|(a, _)| a.clone())
                .unwrap_or_default()
        };
        if account.is_empty() {
            return;
        }
        if let Ok(methods) = face_methods(&account).await {
            let mut s = self.shared.lock().unwrap();
            let still = s
                .state
                .identities
                .get(s.state.identity)
                .map(|(a, _)| a.clone())
                .unwrap_or_default();
            if still == account {
                s.state.methods = methods;
            }
            drop(s);
            push_state(&self.shared, &self.tx);
        }
    }
}

async fn face_methods(account: &str) -> Result<Vec<String>, String> {
    let conn = Connection::system().await.map_err(|e| e.to_string())?;
    let reply = conn
        .call_method(
            Some(FACE_SERVICE),
            FACE_PATH,
            Some(FACE_SERVICE),
            "AdminMethods",
            &(account,),
        )
        .await
        .map_err(|e| e.to_string())?;
    let (methods,): (Vec<String>,) = reply.body().deserialize().map_err(|e| e.to_string())?;
    Ok(methods)
}

async fn face_token(kind: &str, account: &str) -> Result<String, String> {
    let conn = Connection::system().await.map_err(|e| e.to_string())?;
    let reply = conn
        .call_method(
            Some(FACE_SERVICE),
            FACE_PATH,
            Some(FACE_SERVICE),
            "AdminToken",
            &(kind, account),
        )
        .await
        .map_err(|e| match e {
            zbus::Error::MethodError(_, Some(m), _) => m,
            other => other.to_string(),
        })?;
    let (token,): (String,) = reply.body().deserialize().map_err(|e| e.to_string())?;
    Ok(token)
}

async fn session_id_of_self(system: &Connection) -> String {
    if let Ok(id) = std::env::var("XDG_SESSION_ID") {
        if !id.is_empty() {
            return id;
        }
    }
    let pid = std::process::id();
    let reply = system
        .call_method(
            Some("org.freedesktop.login1"),
            "/org/freedesktop/login1",
            Some("org.freedesktop.login1.Manager"),
            "GetSessionByPID",
            &(pid,),
        )
        .await;
    let Ok(reply) = reply else {
        return String::new();
    };
    let Ok(obj): Result<zbus::zvariant::OwnedObjectPath, _> = reply.body().deserialize() else {
        return String::new();
    };
    let Ok(props) = system
        .call_method(
            Some("org.freedesktop.login1"),
            obj.as_str(),
            Some("org.freedesktop.DBus.Properties"),
            "Get",
            &("org.freedesktop.login1.Session", "Id"),
        )
        .await
    else {
        return String::new();
    };
    let body = props.body();
    let Ok(v): Result<ZValue, _> = body.deserialize() else {
        return String::new();
    };
    v.try_clone()
        .ok()
        .and_then(|owned| owned.downcast::<String>().ok().map(|v| v.to_string()))
        .unwrap_or_default()
}

/// g_strcompress: "\n", "\t", "\\" and octal escapes as the helper writes them.
pub fn strcompress(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'\\' {
            out.push(bytes[i]);
            i += 1;
            continue;
        }
        i += 1;
        if i >= bytes.len() {
            break;
        }
        match bytes[i] {
            b'n' => out.push(b'\n'),
            b't' => out.push(b'\t'),
            b'r' => out.push(b'\r'),
            b'\\' => out.push(b'\\'),
            b'"' => out.push(b'"'),
            b'0'..=b'7' => {
                let mut v: u8 = 0;
                let mut n = 0;
                while i < bytes.len() && n < 3 && (b'0'..=b'7').contains(&bytes[i]) {
                    v = v.wrapping_mul(8).wrapping_add(bytes[i] - b'0');
                    i += 1;
                    n += 1;
                }
                out.push(v);
                continue;
            }
            other => out.push(other),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub fn demo_initial(state: &str) -> State {
    demo_state(state)
}

fn demo_state(state: &str) -> State {
    State {
        active: true,
        message: "Changing how visible this computer is on the network needs your password".into(),
        action_id: "io.github.asimaos.manager.shield".into(),
        identities: vec![("debu".into(), "Debu".into())],
        identity: 0,
        prompt: "Password:".into(),
        waiting: true,
        error: if state == "error" {
            "That password wasn't right. Try again.".into()
        } else {
            String::new()
        },
        methods: vec!["fingerprint".into(), "face".into()],
        checking: if state == "fingerprint" {
            "fingerprint".into()
        } else {
            String::new()
        },
    }
}

/// So a caller can check the crate stays alive without a zbus dependency leak.
#[allow(dead_code)]
pub fn json_state(state: &State) -> Value {
    serde_json::json!({ "active": state.active, "message": state.message, "error": state.error })
}

/// Some helper utilities used by tests.
#[allow(dead_code)]
pub fn accounts_of(state: &State) -> Vec<String> {
    state.identities.iter().map(|(a, _)| a.clone()).collect()
}

#[allow(dead_code)]
pub fn channel_pair() -> (Sender<Event>, Receiver<Event>) {
    std::sync::mpsc::channel()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn helper_text_is_unescaped() {
        assert_eq!(strcompress("Password: "), "Password: ");
        assert_eq!(strcompress(r"a\nb"), "a\nb");
        assert_eq!(strcompress("say \\\"hi\\\""), "say \"hi\"");
        assert_eq!(strcompress(r"back\\slash"), "back\\slash");
        assert_eq!(strcompress(r"\101"), "A");
    }

    #[test]
    fn identities_come_from_unix_user_strings() {
        let none = HashMap::new();
        assert_eq!(
            parse_identity("unix-user:root", &none).as_deref(),
            Some("root")
        );
        assert_eq!(parse_identity("unix-group:wheel", &none), None);
    }

    #[test]
    fn demo_states_match_the_qt_app() {
        let plain = demo_initial("");
        assert!(plain.active && plain.waiting);
        assert_eq!(
            plain.methods,
            vec!["fingerprint".to_string(), "face".to_string()]
        );
        let fp = demo_initial("fingerprint");
        assert_eq!(fp.checking, "fingerprint");
        let err = demo_initial("error");
        assert!(!err.error.is_empty());
    }
}

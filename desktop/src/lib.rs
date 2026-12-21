//! Native policy and connection ownership for Studio.
mod store;
use krustdb_client::{Error, Owner, Session, Value};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::Duration,
};
pub use store::*;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub name: String,
    pub environment: String,
    pub host: String,
    pub port: u16,
    #[serde(default)]
    pub tls: bool,
}
impl Profile {
    pub fn local(name: &str, port: u16) -> Self {
        Self {
            name: name.into(),
            environment: "Development".into(),
            host: "127.0.0.1".into(),
            port,
            tls: false,
        }
    }
    fn validate(&self) -> Result<(), String> {
        if self.name.trim().is_empty()
            || self.port == 0
            || !matches!(
                self.environment.as_str(),
                "Development" | "Staging" | "Production"
            )
        {
            return Err("Configuration · Check name, environment and port (1–65535)".into());
        }
        if self.host.trim().is_empty() {
            return Err("Enter a host".into());
        }
        if !self.tls {
            self.local_ip()?;
        }
        Ok(())
    }
    fn local_ip(&self) -> Result<std::net::IpAddr, String> {
        let ip = if self.host == "localhost" {
            std::net::IpAddr::from([127, 0, 0, 1])
        } else {
            self.host
                .parse()
                .map_err(|_| "Configuration · Verified TLS required for remote hosts")?
        };
        if !ip.is_loopback() {
            return Err("Configuration · Verified TLS required for remote hosts".into());
        }
        Ok(ip)
    }
    fn open(&self, timeout: Duration, auth: &str) -> Result<Session, String> {
        self.validate()?;
        let identity = if auth.is_empty() {
            b"studio".as_slice()
        } else {
            auth.as_bytes()
        };
        if self.tls {
            Session::secure(&self.host, self.port, timeout, identity)
        } else {
            Session::local((self.local_ip()?, self.port).into(), timeout, identity)
        }
        .map_err(message)
    }
}
pub fn message(e: Error) -> String {
    match e {
        Error::Certificate => "TLS · Check the certificate, trust chain and host name",
        Error::Deadline => "Timeout · Check latency and service availability",
        Error::Admission => {
            "Admission · Connection closed before acknowledgement. Check access with the operator"
        }
        Error::Negotiation => "Negotiation · Check the q IPC protocol and port",
        Error::Transport => "Reachability · Check host, port and listener",
        Error::Unknown => {
            "Stopped waiting · Server outcome unknown. Reconnect before running another request"
        }
        Error::Limit => "Limit reached · Request fewer rows or columns",
        Error::Closed => "Disconnected · Reconnect to continue",
        Error::Q(bytes) => {
            return match String::from_utf8(bytes) {
                Ok(text) => format!("q error · {text}"),
                Err(e) => format!("q error · bytes {}", grid::hex(e.as_bytes())),
            };
        }
        _ => "Protocol · Unsupported or invalid response",
    }
    .into()
}
#[derive(Serialize, Debug)]
pub struct Target {
    pub id: String,
    pub capability: u8,
}
struct Connection {
    profile: Profile,
    parent: Option<String>,
    owner: Owner,
    _lease: Lease,
    execution: bool,
}
type Leases = Arc<Mutex<HashMap<(String, u16), usize>>>;
struct Lease(Leases, (String, u16));
impl Drop for Lease {
    fn drop(&mut self) {
        let mut map = self.0.lock().unwrap();
        if let Some(n) = map.get_mut(&self.1) {
            *n -= 1;
            if *n == 0 {
                map.remove(&self.1);
            }
        }
    }
}
pub struct Studio {
    leases: Leases,
    timeout: Duration,
    connections: Mutex<HashMap<String, Arc<Connection>>>,
}
impl Studio {
    pub fn new(timeout: Duration) -> Self {
        Self {
            timeout,
            leases: Default::default(),
            connections: Mutex::default(),
        }
    }
    fn reserve(&self, p: &Profile) -> Result<Lease, String> {
        p.validate()?;
        let key = (p.host.to_ascii_lowercase(), p.port);
        let mut leases = self.leases.lock().unwrap();
        let count = leases.entry(key.clone()).or_default();
        if *count >= 4 {
            return Err("Limit of four sessions per endpoint. Close a session first.".into());
        }
        *count += 1;
        Ok(Lease(self.leases.clone(), key))
    }
    pub fn test_connection(&self, p: Profile) -> Result<u8, String> {
        self.test_with(p, "")
    }
    pub fn test_with(&self, p: Profile, auth: &str) -> Result<u8, String> {
        let _lease = self.reserve(&p)?;
        let mut s = p.open(self.timeout, auth)?;
        let cap = s.capability();
        s.close().map_err(message)?;
        Ok(cap)
    }
    pub fn connect(&self, p: Profile) -> Result<Target, String> {
        self.connect_with(p, "")
    }
    pub fn connect_with(&self, p: Profile, auth: &str) -> Result<Target, String> {
        self.admit(p, auth, None)
    }
    fn admit(&self, p: Profile, auth: &str, parent: Option<String>) -> Result<Target, String> {
        let lease = self.reserve(&p)?;
        let session = p.open(self.timeout, auth)?;
        let target = Target {
            id: format!("{}-{}", uuid::Uuid::new_v4(), session.epoch()),
            capability: session.capability(),
        };
        let mut sessions = self.connections.lock().unwrap();
        if parent.as_ref().is_some_and(|id| !sessions.contains_key(id)) {
            return Err("Parent disconnected".into());
        }
        sessions.insert(
            target.id.clone(),
            Arc::new(Connection {
                owner: session.owner().map_err(message)?,
                execution: parent.is_some(),
                profile: p,
                parent,
                _lease: lease,
            }),
        );
        Ok(target)
    }
    pub fn disconnect(&self, id: &str) {
        self.connections.lock().unwrap().retain(|key, c| {
            let keep = key != id && c.parent.as_deref() != Some(id);
            if !keep {
                c.owner.stop_waiting()
            }
            keep
        });
    }
    fn connection(&self, id: &str) -> Result<Arc<Connection>, String> {
        self.connections
            .lock()
            .unwrap()
            .get(id)
            .cloned()
            .ok_or_else(|| message(Error::Closed))
    }
    pub fn execute(&self, id: &str, q: &str) -> Result<Value, String> {
        self.measured(id, q).map(|(v, _)| v)
    }
    fn measured(&self, id: &str, q: &str) -> Result<(Value, usize), String> {
        let c = self.connection(id)?;
        if !c.execution {
            return Err("Browse · Client-side restriction only".into());
        }
        c.owner
            .submit(q.as_bytes(), self.timeout)
            .and_then(|job| job.measured())
            .map_err(message)
    }
}
mod catalog;
pub use catalog::*;
mod inspect;
pub use inspect::*;
mod grid;
pub use grid::*;
mod filter;
pub use filter::*;

mod editor;
pub use editor::*;
mod export;
pub use export::*;

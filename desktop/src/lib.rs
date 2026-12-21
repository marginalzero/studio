//! Native policy and connection ownership for Studio.
use krustdb_client::{Error, Owner, Session, Value};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::Duration,
};

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub name: String,
    pub environment: String,
    pub host: String,
    pub port: u16,
}
impl Profile {
    pub fn local(name: &str, port: u16) -> Self {
        Self {
            name: name.into(),
            environment: "Development".into(),
            host: "127.0.0.1".into(),
            port,
        }
    }
    fn open(&self, timeout: Duration) -> Result<Session, String> {
        if self.name.trim().is_empty()
            || self.port == 0
            || !matches!(
                self.environment.as_str(),
                "Development" | "Staging" | "Production"
            )
        {
            return Err("Configuration · Check name, environment and port (1–65535)".into());
        }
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
        Session::connect((ip, self.port).into(), timeout).map_err(message)
    }
}
pub fn message(e: Error) -> String {
    match e {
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
        Error::Q(bytes) => return format!("q error · {}", String::from_utf8_lossy(&bytes)),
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
    owner: Owner,
    execution: bool,
}
pub struct Studio {
    timeout: Duration,
    connections: Mutex<HashMap<String, Arc<Connection>>>,
}
impl Studio {
    pub fn new(timeout: Duration) -> Self {
        Self {
            timeout,
            connections: Mutex::default(),
        }
    }
    pub fn test_connection(&self, p: Profile) -> Result<u8, String> {
        let mut session = p.open(self.timeout)?;
        let cap = session.capability();
        session.close().map_err(message)?;
        Ok(cap)
    }
    pub fn connect(&self, p: Profile) -> Result<Target, String> {
        let session = p.open(self.timeout)?;
        let target = Target {
            id: session.epoch().to_string(),
            capability: session.capability(),
        };
        self.connections.lock().unwrap().insert(
            target.id.clone(),
            Arc::new(Connection {
                owner: session.owner().map_err(message)?,
                execution: false,
            }),
        );
        Ok(target)
    }
    pub fn disconnect(&self, id: &str) {
        if let Some(c) = self.connections.lock().unwrap().remove(id) {
            c.owner.stop_waiting()
        }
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
        let c = self.connection(id)?;
        if !c.execution {
            return Err("Browse · Client-side restriction only".into());
        }
        c.owner
            .submit(q.as_bytes(), self.timeout)
            .and_then(|job| job.wait())
            .map_err(message)
    }
}

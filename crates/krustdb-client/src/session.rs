use crate::{Error, LIMIT, Value};
use std::{
    io::{self, Read, Write},
    net::{Shutdown, SocketAddr, TcpStream},
    time::Duration,
};

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        match e.kind() {
            io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock => Error::Deadline,
            _ => Error::Transport,
        }
    }
}
pub struct Session {
    socket: Option<TcpStream>,
    capability: u8,
}
impl Session {
    pub fn connect(addr: SocketAddr, timeout: Duration) -> Result<Self, Error> {
        if !addr.ip().is_loopback() || addr.port() == 0 || timeout.is_zero() {
            return Err(Error::Configuration);
        }
        let mut socket = TcpStream::connect_timeout(&addr, timeout)?;
        socket.set_read_timeout(Some(timeout))?;
        socket.set_write_timeout(Some(timeout))?;
        socket.write_all(b"studio\x06\0")?;
        let mut hello = [0];
        if socket.read(&mut hello)? == 0 {
            return Err(Error::Admission);
        }
        if hello[0] > 6 {
            return Err(Error::Negotiation);
        }
        Ok(Self {
            socket: Some(socket),
            capability: hello[0],
        })
    }
    pub fn capability(&self) -> u8 {
        self.capability
    }
    pub fn is_closed(&self) -> bool {
        self.socket.is_none()
    }
    pub fn close(&mut self) -> Result<(), Error> {
        if let Some(s) = self.socket.take() {
            s.shutdown(Shutdown::Both)?
        }
        Ok(())
    }
    pub fn execute(&mut self, q: &[u8]) -> Result<Value, Error> {
        if q.len() > LIMIT - 14 {
            return Err(Error::Limit);
        }
        let result = Self::request(
            self.socket.as_mut().ok_or(Error::Closed)?,
            self.capability,
            q,
        );
        if !matches!(result, Ok(_) | Err(Error::Q(_) | Error::Unsupported(_))) {
            let _ = self.close();
        }
        result
    }
    fn request(s: &mut TcpStream, cap: u8, q: &[u8]) -> Result<Value, Error> {
        let mut request = vec![1, 1, 0, 0];
        request.extend((q.len() as u32 + 14).to_le_bytes());
        request.extend([10, 0]);
        request.extend((q.len() as u32).to_le_bytes());
        request.extend(q);
        s.write_all(&request)?;
        let (kind, value) = crate::frame::receive(s, cap)?;
        if kind != 2 {
            return Err(Error::Malformed);
        }
        value
    }
}

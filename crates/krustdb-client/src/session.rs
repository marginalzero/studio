use crate::{Error, LIMIT, Value};
use std::{
    io::{self, Read, Write},
    net::{Shutdown, SocketAddr, TcpStream},
    time::Duration,
};
use std::{
    sync::atomic::{AtomicU64, Ordering},
    time::Instant,
};

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        match e.kind() {
            io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock => Error::Deadline,
            _ => Error::Transport,
        }
    }
}
static NEXT: AtomicU64 = AtomicU64::new(1);
pub struct Session {
    epoch: u64,
    timeout: Duration,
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
            epoch: NEXT.fetch_add(1, Ordering::Relaxed),
            timeout,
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
    pub fn epoch(&self) -> u64 {
        self.epoch
    }
    pub(crate) fn interrupt(&self) -> Result<TcpStream, Error> {
        Ok(self.socket.as_ref().ok_or(Error::Closed)?.try_clone()?)
    }
    pub fn execute(&mut self, q: &[u8]) -> Result<Value, Error> {
        let deadline = Instant::now()
            .checked_add(self.timeout)
            .ok_or(Error::Configuration)?;
        self.run(q, deadline, |_| Ok(()))
    }
    pub(crate) fn run(
        &mut self,
        q: &[u8],
        deadline: Instant,
        mut emit: impl FnMut(Value) -> Result<(), Error>,
    ) -> Result<Value, Error> {
        if q.len() > LIMIT - 14 {
            return Err(Error::Limit);
        }
        let mut wire = Timed {
            socket: self.socket.as_mut().ok_or(Error::Closed)?,
            deadline,
        };
        let result = (|| {
            let mut request = vec![1, 1, 0, 0];
            request.extend((q.len() as u32 + 14).to_le_bytes());
            request.extend([10, 0]);
            request.extend((q.len() as u32).to_le_bytes());
            request.extend(q);

            wire.send(&request)?;
            loop {
                let (kind, value) = crate::frame::receive(&mut wire, self.capability)?;
                match kind {
                    0 => emit(value?)?,
                    1 => wire.send(b"\x01\x02\0\0\x11\0\0\0\x80refused\0")?,
                    _ => return value,
                }
            }
        })();
        if !matches!(result, Ok(_) | Err(Error::Q(_) | Error::Unsupported(_))) {
            let _ = self.close();
        }
        result
    }
}
struct Timed<'a> {
    socket: &'a mut TcpStream,
    deadline: Instant,
}
impl Timed<'_> {
    fn remaining(&self) -> io::Result<Duration> {
        self.deadline
            .checked_duration_since(Instant::now())
            .filter(|t| !t.is_zero())
            .ok_or(io::ErrorKind::TimedOut.into())
    }
    fn send(&mut self, mut bytes: &[u8]) -> io::Result<()> {
        while !bytes.is_empty() {
            self.socket.set_write_timeout(Some(self.remaining()?))?;
            let n = self.socket.write(bytes)?;
            if n == 0 {
                return Err(io::ErrorKind::WriteZero.into());
            }
            bytes = &bytes[n..]
        }
        Ok(())
    }
}
impl Read for Timed<'_> {
    fn read(&mut self, dst: &mut [u8]) -> io::Result<usize> {
        self.socket.set_read_timeout(Some(self.remaining()?))?;
        self.socket.read(dst)
    }
}

//! Typed q IPC values and a synchronous client.
mod session;
pub use session::Session;
pub const LIMIT: usize = 8 * 1024 * 1024;
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    Malformed,
    Limit,
    Transport,
    Deadline,
    Negotiation,
    Admission,
    Configuration,
    Closed,
    Q(Vec<u8>),
    Unsupported(i8),
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Value {
    tag: i8,
    attr: u8,
    count: usize,
    data: Vec<u8>,
}
impl Value {
    pub fn long(n: i64) -> Self {
        Self {
            tag: -7,
            attr: 0,
            count: 1,
            data: n.to_le_bytes().to_vec(),
        }
    }
    pub fn tag(&self) -> i8 {
        self.tag
    }
    pub fn attribute(&self) -> u8 {
        self.attr
    }
    pub fn count(&self) -> usize {
        self.count
    }
    pub fn bytes(&self) -> &[u8] {
        &self.data
    }
    pub fn as_long(&self) -> Option<i64> {
        if self.tag == -7 {
            Some(i64::from_le_bytes(self.data[..].try_into().ok()?))
        } else {
            None
        }
    }
    pub fn encode(&self) -> Vec<u8> {
        let mut out = vec![self.tag as u8];
        if self.tag >= 0 {
            out.push(self.attr);
            out.extend((self.count as u32).to_le_bytes())
        }
        out.extend(&self.data);
        out
    }
    pub fn decode(body: &[u8]) -> Result<Self, Error> {
        if body.len() > LIMIT - 8 {
            return Err(Error::Limit);
        }
        let (&b, bytes) = body.split_first().ok_or(Error::Malformed)?;
        let tag = b as i8;
        if tag == i8::MIN {
            return match bytes.strip_suffix(&[0]) {
                Some(err) if !err.contains(&0) => Err(Error::Q(err.to_vec())),
                _ => Err(Error::Malformed),
            };
        }
        let (attr, count, data) = if tag >= 0 {
            if bytes.len() < 5 {
                return Err(Error::Malformed);
            }
            (
                bytes[0],
                u32::from_le_bytes(bytes[1..5].try_into().unwrap()) as usize,
                &bytes[5..],
            )
        } else {
            (0, 1, bytes)
        };
        let valid = match tag.abs() {
            5 => data.len() == count * 2,
            7 | 12 => data.len() == count * 8,
            10 => data.len() == count,
            11 => {
                (data.is_empty() || data.ends_with(&[0]))
                    && data.iter().filter(|&&b| b == 0).count() == count
            }
            _ => return Err(Error::Unsupported(tag)),
        };
        if !valid {
            return Err(Error::Malformed);
        }
        Ok(Self {
            tag,
            attr,
            count,
            data: data.to_vec(),
        })
    }
}

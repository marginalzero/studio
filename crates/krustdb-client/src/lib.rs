//! Typed q IPC values. Integer sentinels retain their full bit patterns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    Malformed,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Value(i64);
impl Value {
    pub fn long(n: i64) -> Self {
        Self(n)
    }
    pub fn tag(&self) -> i8 {
        -7
    }
    pub fn as_long(&self) -> Option<i64> {
        Some(self.0)
    }
    pub fn encode(&self) -> Vec<u8> {
        let mut out = vec![self.tag() as u8];
        out.extend(self.0.to_le_bytes());
        out
    }
    pub fn decode(body: &[u8]) -> Result<Self, Error> {
        let Some((&249, bytes)) = body.split_first() else {
            return Err(Error::Malformed);
        };
        Ok(Self::long(i64::from_le_bytes(
            bytes.try_into().map_err(|_| Error::Malformed)?,
        )))
    }
}

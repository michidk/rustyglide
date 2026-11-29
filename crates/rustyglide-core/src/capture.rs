//! Versioned command recordings. Start before the first texture or draw, then
//! replay each chunk on a fresh renderer of the recorded size. Texture uploads
//! and draw state are owned by the recording; no guest pointers are retained.
use crate::Command;
use std::io::{self, Read, Write};

const MAGIC: &[u8; 8] = b"RGCAP003";
const MAX_CHUNK: u64 = 64 << 20;

#[derive(serde::Serialize, serde::Deserialize)]
pub struct Chunk {
    pub size: (u32, u32),
    pub commands: Vec<Command>,
}

pub struct Recorder<W: Write>(W);
impl<W: Write> Recorder<W> {
    pub fn new(mut writer: W) -> io::Result<Self> {
        writer.write_all(MAGIC)?;
        Ok(Self(writer))
    }
    pub fn record(&mut self, size: (u32, u32), commands: &[Command]) -> io::Result<()> {
        let chunk = Chunk { size, commands: commands.to_vec() };
        let bytes = postcard::to_allocvec(&chunk).map_err(io::Error::other)?;
        if bytes.len() as u64 > MAX_CHUNK {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "capture chunk exceeds 64 MiB"));
        }
        self.0.write_all(&(bytes.len() as u64).to_le_bytes())?;
        self.0.write_all(&bytes)?;
        self.0.flush()
    }
}

pub struct Replay<R: Read>(R);
impl<R: Read> Replay<R> {
    pub fn new(mut reader: R) -> io::Result<Self> {
        let mut magic = [0; 8];
        reader.read_exact(&mut magic)?;
        if &magic != MAGIC {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "unsupported command capture"));
        }
        Ok(Self(reader))
    }
    pub fn next_chunk(&mut self) -> io::Result<Option<Chunk>> {
        let mut len = [0; 8];
        if self.0.read(&mut len[..1])? == 0 {
            return Ok(None);
        }
        self.0.read_exact(&mut len[1..])?;
        let len = u64::from_le_bytes(len);
        if len > MAX_CHUNK {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "capture chunk exceeds 64 MiB"));
        }
        let mut bytes = vec![0; len as usize];
        self.0.read_exact(&mut bytes)?;
        let (chunk, remaining) = postcard::take_from_bytes(&bytes).map_err(io::Error::other)?;
        if !remaining.is_empty() {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "trailing capture data"));
        }
        Ok(Some(chunk))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn truncated_chunks_and_unknown_versions_are_rejected() {
        assert!(Replay::new(&b"RGCAP001"[..]).is_err());
        let mut bytes = Vec::new();
        Recorder::new(&mut bytes).unwrap().record((32, 24), &[Command::Swap { interval: 1 }]).unwrap();
        let mut replay = Replay::new(bytes.as_slice()).unwrap();
        let chunk = replay.next_chunk().unwrap().unwrap();
        assert_eq!(chunk.size, (32, 24));
        assert!(matches!(chunk.commands.as_slice(), [Command::Swap { interval: 1 }]));
        assert!(replay.next_chunk().unwrap().is_none());
        bytes.pop();
        assert!(Replay::new(bytes.as_slice()).unwrap().next_chunk().is_err());
        let oversized = [MAGIC.as_slice(), &(MAX_CHUNK + 1).to_le_bytes()].concat();
        assert!(Replay::new(oversized.as_slice()).unwrap().next_chunk().is_err());
        let mut bytes = Vec::new();
        Recorder::new(&mut bytes).unwrap().record((1, 1), &[]).unwrap();
        let len = u64::from_le_bytes(bytes[8..16].try_into().unwrap());
        bytes[8..16].copy_from_slice(&(len + 1).to_le_bytes());
        bytes.push(0);
        assert!(Replay::new(bytes.as_slice()).unwrap().next_chunk().is_err());
    }
}

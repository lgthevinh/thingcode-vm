use super::error::ImageError::{self, *};

pub const MAGIC: [u8; 4] = *b"TCVM";
pub const VERSION: u16 = 1;
pub const HEADER_LEN: usize = 20;

pub struct Image<'p> {
    pub target: u16,
    pub mem_len: u32,
    pub code: &'p [u8],
    pub data: &'p [u8],
}

struct Header {
    target: u16,
    mem_len: u32,
    code_len: usize,
    data_len: usize,
}

impl<'p> Image<'p> {
    pub fn parse(bytes: &'p [u8]) -> Result<Self, ImageError> {
        let (header, body) = bytes.split_first_chunk::<HEADER_LEN>().ok_or(BadImage)?;
        let header = Header::new(header)?;
        // nothing may trail the data
        if header.code_len.checked_add(header.data_len) != Some(body.len()) {
            return Err(BadImage);
        }

        let (code, data) = body.split_at(header.code_len);
        Ok(Self {
            target: header.target,
            mem_len: header.mem_len,
            code,
            data,
        })
    }

    /// Total image length in bytes, read from its header alone.
    pub fn len(header: &[u8; HEADER_LEN]) -> Result<usize, ImageError> {
        let header = Header::new(header)?;
        HEADER_LEN
            .checked_add(header.code_len)
            .and_then(|n| n.checked_add(header.data_len))
            .ok_or(BadImage)
    }
}

impl Header {
    fn new(header: &[u8; HEADER_LEN]) -> Result<Self, ImageError> {
        let u16_at = |i: usize| u16::from_le_bytes([header[i], header[i + 1]]);
        let u32_at = |i: usize| u32::from_le_bytes([header[i], header[i + 1], header[i + 2], header[i + 3]]);

        if header[..4] != MAGIC {
            return Err(BadImage);
        }
        let version = u16_at(4);
        if version != VERSION {
            return Err(BadVersion(version));
        }

        let mem_len = u32_at(8);
        let code_len = u32_at(12);
        let data_len = u32_at(16);
        // code is whole words, and data must fit in the memory the program asks for
        if !code_len.is_multiple_of(4) || data_len > mem_len {
            return Err(BadImage);
        }

        Ok(Self {
            target: u16_at(6),
            mem_len,
            code_len: code_len as usize,
            data_len: data_len as usize,
        })
    }
}

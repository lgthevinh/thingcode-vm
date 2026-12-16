use crate::error::ErrorKind::{self, *};

pub const MAGIC: [u8; 4] = *b"TCVM";
pub const VERSION: u16 = 1;
pub const HEADER_LEN: usize = 20;

pub struct Image<'p> {
    pub target: u16,
    pub mem_len: u32,
    pub code: &'p [u8],
    pub data: &'p [u8],
}

impl<'p> Image<'p> {
    pub fn parse(bytes: &'p [u8]) -> Result<Self, ErrorKind> {
        let (header, body) = bytes.split_first_chunk::<HEADER_LEN>().ok_or(BadImage)?;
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
        let code_len = u32_at(12) as usize;
        let data_len = u32_at(16);
        // code is whole words, data must fit in the memory the program asks for, and nothing may trail
        if !code_len.is_multiple_of(4)
            || data_len > mem_len
            || code_len.checked_add(data_len as usize) != Some(body.len())
        {
            return Err(BadImage);
        }

        let (code, data) = body.split_at(code_len);
        Ok(Self {
            target: u16_at(6),
            mem_len,
            code,
            data,
        })
    }
}

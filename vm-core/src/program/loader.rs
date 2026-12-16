use super::error::{ImageError, LoadError};
use super::image::{HEADER_LEN, Image};

pub trait Loader {
    type Error;
    fn read(&mut self, offset: u32, buf: &mut [u8]) -> Result<(), Self::Error>;
}

/// Reads the image at the start of `loader` into `buf` and returns its bytes.
pub fn read_image<'b, L: Loader>(loader: &mut L, buf: &'b mut [u8]) -> Result<&'b [u8], LoadError<L::Error>> {
    // the header gives the image length, so only that much is read
    let mut header = [0; HEADER_LEN];
    loader.read(0, &mut header).map_err(LoadError::Loader)?;
    let need = Image::len(&header).map_err(LoadError::Image)?;
    let have = buf.len();
    let image = buf
        .get_mut(..need)
        .ok_or(LoadError::Image(ImageError::TooLarge { need, have }))?;
    loader.read(0, image).map_err(LoadError::Loader)?;
    Ok(image)
}

use super::error::{ImageError, LoadError};
use super::image::{HEADER_LEN, Image};

pub trait Loader {
    type Error;

    fn read(&mut self, offset: u32, buf: &mut [u8]) -> Result<(), Self::Error>;

    fn load<'b>(&mut self, buf: &'b mut [u8]) -> Result<Image<'b>, LoadError<Self::Error>> {
        let mut header = [0; HEADER_LEN];
        self.read(0, &mut header).map_err(LoadError::Loader)?;
        let need = Image::len(&header).map_err(LoadError::Image)?;
        let have = buf.len();
        let image = buf
            .get_mut(..need)
            .ok_or(LoadError::Image(ImageError::TooLarge { need, have }))?;
        self.read(0, image).map_err(LoadError::Loader)?;
        Image::parse(image).map_err(LoadError::Image)
    }
}

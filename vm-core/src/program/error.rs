use core::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageError {
    BadImage,
    BadVersion(u16),
    WrongTarget(u16),
    MemTooSmall { need: u32, have: usize },
    TooLarge { need: usize, have: usize },
}

impl fmt::Display for ImageError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::BadImage => write!(f, "not a valid Thingcode image"),
            Self::BadVersion(v) => write!(f, "image format version {v} is not supported"),
            Self::WrongTarget(t) => write!(f, "image is built for target {t}, not this runtime"),
            Self::MemTooSmall { need, have } => {
                write!(f, "program needs {need} bytes of memory, the runtime has {have}")
            }
            Self::TooLarge { need, have } => write!(f, "image is {need} bytes, the buffer holds {have}"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadError<E> {
    Loader(E),
    Image(ImageError),
}

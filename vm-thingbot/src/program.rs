use esp_bootloader_esp_idf::partitions::{self, FlashRegion, PARTITION_TABLE_MAX_LEN};
use esp_hal::peripherals::FLASH;
use esp_storage::FlashStorage;
use static_cell::ConstStaticCell;
use vm_core::{Context, Image, LoadError, Loader, Memory};

use crate::runtime::ThingbotRuntime;

const PARTITION: &str = "thingcode";
const IMAGE_MAX: usize = 16 * 1024;

static IMAGE: ConstStaticCell<[u8; IMAGE_MAX]> = ConstStaticCell::new([0; IMAGE_MAX]);

struct Partition<'a, 'd>(FlashRegion<'a, 'd>);

impl Loader for Partition<'_, '_> {
    type Error = partitions::Error;

    fn read(&mut self, offset: u32, buf: &mut [u8]) -> Result<(), Self::Error> {
        self.0.read(offset, buf)
    }
}

pub fn load(
    flash: FLASH<'static>,
    memory: Memory<'static>,
    rt: &ThingbotRuntime,
) -> Result<Context<'static>, LoadError<partitions::Error>> {
    let image = load_image(flash)?;
    Context::new(memory, rt, &image).map_err(LoadError::Image)
}

#[allow(
    clippy::large_stack_frames,
    reason = "the 3 KB partition table buffer is used once at boot"
)]
fn load_image(flash: FLASH<'static>) -> Result<Image<'static>, LoadError<partitions::Error>> {
    let mut storage = FlashStorage::new(flash);
    let mut table = [0; PARTITION_TABLE_MAX_LEN];
    let table = partitions::read_partition_table(&mut storage, &mut table).map_err(LoadError::Loader)?;
    let entry = table
        .iter()
        .find(|e| e.label_as_str() == PARTITION)
        .ok_or(LoadError::Loader(partitions::Error::Invalid))?;
    let mut partition = Partition(entry.as_flash_region(&mut storage));
    partition.load(IMAGE.take())
}

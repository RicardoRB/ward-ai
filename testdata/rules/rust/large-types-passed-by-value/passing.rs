#[derive(Clone, Copy)]
struct Block {
    data: [u8; 300],
}

struct Heavy {
    data: [u8; 512],
}

pub fn open(block: Block) -> u8 {
    block.data[0]
}

fn by_reference(block: &Block) -> u8 {
    block.data[0]
}

fn small(data: [u8; 100]) -> u8 {
    data[0]
}

fn moved(heavy: Heavy) -> u8 {
    heavy.data[0]
}

fn limit(data: [u8; 256]) -> u8 {
    data[0]
}

trait Reader {
    fn read(&self, data: [u8; 512]) -> u8;
}

impl Reader for Block {
    fn read(&self, data: [u8; 512]) -> u8 {
        data[0]
    }
}

extern "C" fn foreign(data: [u8; 512]) -> u8 {
    data[0]
}

#[no_mangle]
fn symbol(data: [u8; 512]) -> u8 {
    data[0]
}

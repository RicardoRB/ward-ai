#[derive(Clone, Copy)]
struct Block {
    data: [u8; 300],
}

fn take(block: Block) -> u8 {
    block.data[0]
}

fn take_array(data: [u8; 512]) -> u8 {
    data[0]
}

pub(crate) fn crate_wide(data: [u32; 100]) -> u32 {
    data[0]
}

pub fn open_in_binary(block: Block) -> u8 {
    block.data[0]
}

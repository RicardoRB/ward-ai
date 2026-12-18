#[derive(Clone, Copy)]
pub struct Block {
    data: [u8; 300],
}

pub mod open {
    pub fn read(block: crate::Block) -> u8 {
        block.data[0]
    }
}

mod listed {
    pub fn named(block: crate::Block) -> u8 {
        block.data[0]
    }
}

pub use listed::named;

mod globbed {
    pub fn everything(block: crate::Block) -> u8 {
        block.data[0]
    }
}

pub use globbed::*;

mod renamed {
    pub fn original(block: crate::Block) -> u8 {
        block.data[0]
    }
}

pub use renamed::original as other;

mod outer {
    pub mod inner {
        pub fn deep(block: crate::Block) -> u8 {
            block.data[0]
        }
    }
}

pub use outer::inner;

mod methods {
    pub struct Holder;

    impl Holder {
        pub fn take(&self, block: crate::Block) -> u8 {
            block.data[0]
        }
    }
}

pub fn top(block: Block) -> u8 {
    block.data[0]
}

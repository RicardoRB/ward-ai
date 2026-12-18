#[derive(Clone, Copy)]
pub struct Block {
    data: [u8; 300],
}

mod internals {
    pub fn read(block: super::Block) -> u8 {
        block.data[0]
    }
}

pub(crate) mod shared {
    pub fn peek(block: super::Block) -> u8 {
        block.data[1]
    }
}

mod outer {
    pub mod inner {
        pub fn deep(block: crate::Block) -> u8 {
            block.data[2]
        }
    }
}

pub mod open {
    mod helpers {
        pub fn assist(block: crate::Block) -> u8 {
            block.data[3]
        }
    }

    pub fn call(block: crate::Block) -> u8 {
        helpers::assist(block)
    }
}

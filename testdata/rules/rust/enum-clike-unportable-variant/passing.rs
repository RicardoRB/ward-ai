enum Small {
    Low = 1,
    Top = 0x7fff_ffff,
    Max = 2147483647,
}

#[repr(u64)]
enum Wide {
    High = 0x1_0000_0000,
}

// enum Note { High = 0x1_0000_0000 }
const NOTE: &str = "enum Note { High = 0x1_0000_0000 }";

use std::collections::HashMap;
use std::mem;

fn build() {
    let map = HashMap::<u8, u8>::new();
    let short = mem::size_of::<u8>();
    let local = crate::helper::inner::run();
    let own = self::helper::run();
    let note = "std::collections::HashMap::new()";
    // std::collections::HashMap::new()
    let _ = (map, short, local, own, note);
}

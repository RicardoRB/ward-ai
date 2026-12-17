use std::cell::UnsafeCell;
use std::cell::UnsafeCell as RawUnsafeCell;
use std::cell::RefCell as Cell;

fn main() {
    let note = "use std::cell::UnsafeCell as Cell;";
    // use std::cell::UnsafeCell as Cell;
    let _ = note;
}

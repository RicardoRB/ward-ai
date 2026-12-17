use std::cell::Cell;
use std::sync::atomic::AtomicUsize;
use std::sync::Mutex;

const COUNTER: AtomicUsize = AtomicUsize::new(0);
const LOCK: Mutex<u8> = Mutex::new(0);
const SLOT: Cell<u8> = Cell::new(0);
const PATHED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

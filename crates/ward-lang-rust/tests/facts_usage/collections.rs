use super::{collection, Batch, COLLECTION_USES, NEVER_READ, WRITE_LOCK};

const WRITES: [&str; 17] = [
    "push", "push_back", "push_front", "insert", "extend", "clear", "sort", "sort_by", "sort_by_key", "sort_unstable", "sort_unstable_by",
    "sort_unstable_by_key", "reverse", "dedup", "truncate", "reserve", "shrink_to_fit",
];
const COLLECTIONS: [&str; 7] = ["Vec", "VecDeque", "HashMap", "HashSet", "BTreeMap", "BTreeSet", "BinaryHeap"];

#[test]
fn a_collection_that_is_only_pushed_to_is_noted() {
    let mut b = Batch::new();
    b.collection(&collection("Vec::<u8>", "v.push(1);"), true);
    b.run();
}

#[test]
fn every_writing_method_leaves_a_collection_unread() {
    let mut b = Batch::new();
    for method in WRITES {
        let source = collection("Vec::<u8>", &format!("v.{method}(1);"));
        b.collection(&source, true);
    }
    b.run();
}

#[test]
fn every_standard_collection_is_a_collection() {
    let mut b = Batch::new();
    for name in COLLECTIONS {
        let source = collection(name, "v.clear();");
        b.collection(&source, true);
    }
    b.run();
}

#[test]
fn other_types_are_not_collections() {
    let mut b = Batch::new();
    b.collection(&collection("String", "v.clear();"), false);
    let own = "struct Vec;\nimpl Vec { fn new() -> Vec { Vec } fn clear(&mut self) {} }\npub fn f() { let mut v = Vec::new(); v.clear(); }";
    b.collection(own, false);
    let unknown = "pub fn f() { let mut v = Missing::new(); v.clear(); }";
    b.collection(unknown, false);
    b.run();
}

#[test]
fn a_collection_that_is_read_is_not_noted() {
    let mut b = Batch::new();
    b.collection(&collection("Vec::<u8>", "v.push(1); let n = v.len();"), false);
    b.collection(&collection("Vec::<u8>", "v.push(1); v.pop();"), false);
    b.collection(&collection("Vec::<u8>", "v.push(1); drop(v);"), false);
    b.collection(&collection("Vec::<u8>", "let n = v.push(1);"), false);
    b.collection(&collection("Vec::<u8>", "let w = &v;"), false);
    b.run();
}

#[test]
fn a_collection_that_is_never_used_or_not_mutable_is_not_noted() {
    let mut b = Batch::new();
    b.collection(&collection("Vec::<u8>", ""), false);
    let immutable = format!("{COLLECTION_USES}pub fn f() {{ let v = Vec::<u8>::new(); v.clear(); }}");
    b.no_in(&immutable, "let v", "v", NEVER_READ);
    b.run();
}

#[test]
fn a_collection_named_in_a_format_string_is_not_noted() {
    let mut b = Batch::new();
    b.collection(&collection("Vec::<u8>", "v.push(1); println!(\"{v:?}\");"), false);
    b.collection(&collection("Vec::<u8>", "v.push(1); println!(\"{}\", v.len());"), false);
    b.run();
}

#[test]
fn a_collection_whose_name_is_bound_twice_is_not_noted() {
    let mut b = Batch::new();
    b.collection(&collection("Vec::<u8>", "v.push(1); { let mut v = Vec::<u8>::new(); v.push(2); }"), false);
    b.run();
}

#[test]
fn a_collection_whose_slot_is_only_written_through_entry_is_noted() {
    let mut b = Batch::new();
    b.entry_slot("v.entry(1).or_default();", true);
    b.entry_slot("v.entry(1).or_insert(Vec::new());", true);
    b.entry_slot("v.entry(1).or_insert_with(Vec::new);", true);
    b.entry_slot("v.entry(1).or_insert_with_key(|_| Vec::new());", true);
    b.entry_slot("v.entry(1).or_default().push(2);", true);
    b.entry_slot("v.entry(1).or_default().extend([2]);", true);
    b.entry_slot("*v.entry(1).or_default() = Vec::new();", true);
    b.entry_slot("*v.entry(1).or_default() += 1;", true);
    b.run();
}

#[test]
fn a_collection_whose_entry_slot_is_read_is_not_noted() {
    let mut b = Batch::new();
    b.entry_slot("let slot = v.entry(1).or_default();", false);
    b.entry_slot("let n = v.entry(1).or_default().len();", false);
    b.entry_slot("v.entry(1).or_default().len();", false);
    b.entry_slot("let n = *v.entry(1).or_default();", false);
    b.entry_slot("let e = v.entry(1);", false);
    b.entry_slot("v.entry(1).and_modify(|slot| slot.clear());", false);
    b.entry_slot("v.other(1).or_default();", false);
    b.entry_slot("-v.entry(1).or_default();", false);
    b.entry_slot("-v.entry(1).or_default() = 5;", false);
    b.entry_slot("let mut x = Vec::new(); x = *v.entry(1).or_default();", false);
    b.entry_slot("*v.entry(1).or_default() + 1;", false);
    b.entry_slot("v.entry(1).or_default().pop();", false);
    b.entry_slot("let n = v.entry(1).or_default().push(1);", false);
    b.run();
}

#[test]
fn a_write_that_ends_the_function_is_not_a_statement() {
    let mut b = Batch::new();
    let tail = format!("{COLLECTION_USES}pub fn f() {{ let mut v = HashMap::<u8, u8>::new(); *v.entry(1).or_default() = 5 }}");
    b.collection(&tail, false);
    let write = format!("{COLLECTION_USES}pub fn f() {{ let mut v = HashMap::<u8, Vec<u8>>::new(); v.entry(1).or_default().push(2) }}");
    b.collection(&write, false);
    b.run();
}

#[test]
fn a_write_lock_whose_guard_only_reads_is_noted() {
    let mut b = Batch::new();
    b.lock("let g = l.write().unwrap(); g.len()", true);
    b.lock("let g = l.write().expect(\"poisoned\"); g.len() + g.capacity()", true);
    b.run();
}

#[test]
fn a_write_lock_whose_guard_changes_the_value_is_not_noted() {
    let mut b = Batch::new();
    b.lock("let mut g = l.write().unwrap(); g.push(1); g.len()", false);
    b.lock("let g = l.write().unwrap(); g.len() + g.iter().count() + { let mut h = g; h.pop(); 0 }", false);
    b.run();
}

#[test]
fn a_write_lock_guard_that_is_never_used_or_not_called_is_not_noted() {
    let mut b = Batch::new();
    b.lock("let _g = l.write().unwrap(); 0", false);
    b.lock("let g = l.write().unwrap(); let n = (*g).len(); n", false);
    b.lock("let g = l.write().unwrap(); drop(g); 0", false);
    b.run();
}

#[test]
fn a_guard_named_in_a_format_string_or_bound_twice_is_not_noted() {
    let mut b = Batch::new();
    b.lock("let g = l.write().unwrap(); println!(\"{g:?}\"); g.len()", false);
    b.lock("let g = l.write().unwrap(); let g = 1usize; g", false);
    b.run();
}

#[test]
fn a_read_lock_or_another_unwrap_is_not_a_write_lock_for_reading() {
    let mut b = Batch::new();
    b.lock("let g = l.read().unwrap(); g.len()", false);
    b.lock("let g = l.write().unwrap_or_else(|e| e.into_inner()); g.len()", false);
    b.lock("let g = l.write().unwrap_or_default(); g.len()", false);
    b.lock("let g = l.write().ok().unwrap(); g.len()", false);
    b.run();
}

#[test]
fn a_write_method_of_another_type_is_not_a_write_lock() {
    let mut b = Batch::new();
    let source = "pub struct L;\nimpl L { pub fn write(&self) -> Result<String, ()> { Ok(String::new()) } }\npub fn f(l: &L) -> usize { let g = l.write().unwrap(); g.len() }";
    b.no(source, "l.write()", WRITE_LOCK);
    b.run();
}

use std::collections::{HashMap, VecDeque};
use std::ops::Index;

pub fn checked(values: &[u32]) -> u32 {
    assert!(values.len() > 2);
    values[0] + values[1] + values[2]
}
pub fn guarded(values: &[u32]) -> u32 {
    if values.len() < 3 {
        return 0;
    }
    values[0] + values[1] + values[2]
}
pub fn two(values: &[u32]) -> u32 {
    values[0] + values[1]
}
pub fn other(a: &[u32], b: &[u32]) -> u32 {
    a[0] + a[1] + b[2]
}

pub fn fixed(values: [u8; 4], by_ref: &[u8; 4]) -> u8 {
    values[0] + values[1] + values[2] + by_ref[0] + by_ref[1] + by_ref[2]
}

pub struct Table(u32);

impl Index<usize> for Table {
    type Output = u32;
    fn index(&self, _: usize) -> &u32 {
        &self.0
    }
}

pub fn own_index(table: Table) -> u32 {
    table[0] + table[1] + table[2]
}

pub fn keyed(queue: VecDeque<u32>, map: HashMap<usize, u32>) -> u32 {
    queue[0] + queue[1] + queue[2] + map[&0] + map[&1] + map[&2]
}

pub fn unknown(values: Missing) -> u32 {
    values[0] + values[1] + values[2]
}

pub fn pieces(values: &[u32]) -> u32 {
    let mut total = 0;
    for chunk in values.chunks_exact(3) {
        total += chunk[0] + chunk[1] + chunk[2];
    }
    for (_, window) in values.windows(3).enumerate() {
        total += window[0] + window[1] + window[2];
    }
    let mut parts = values.chunks_exact(3);
    if let Some(part) = parts.next() {
        total += part[0] + part[1] + part[2];
    }
    total + values.chunks_exact(3).map(|three| three[0] + three[1] + three[2]).sum::<u32>()
}

pub fn taken_apart(values: &[u32], others: Vec<u32>) -> u32 {
    let [_, _, _, ..] = values else { return 0 };
    let first = values[0] + values[1] + values[2];
    match others.as_slice() {
        [_, _, _] => others[0] + others[1] + others[2] + first,
        _ => first,
    }
}

pub fn written() -> u32 {
    let values = vec![1, 2, 3];
    let zeros = vec![0; 3];
    values[0] + values[1] + values[2] + zeros[0] + zeros[1] + zeros[2]
}

pub fn highest_first(values: &mut Vec<u32>) {
    values[2] = 1;
    values[1] = 2;
    values[0] = 3;
}

pub fn apart(values: &[u32], which: u32) -> u32 {
    match which {
        0 => values[0],
        1 => values[1],
        _ => values[2],
    }
}

pub fn branches(values: &[u32], flag: bool) -> u32 {
    let one = if flag { values[0] } else { values[1] };
    let two = || values[2];
    one + two()
}

pub fn changed(mut values: Vec<u32>, mut more: Vec<u32>) -> u32 {
    let first = values[0] + values[1];
    values.push(1);
    let second = values[2];
    let third = more[0] + more[1];
    more = Vec::new();
    first + second + third + more[2]
}

pub fn rebound(values: &[u32], longer: &[u32]) -> u32 {
    let first = values[0] + values[1];
    let values = longer;
    first + values[2]
}

pub fn counted(size: usize) -> Vec<bool> {
    let mut marked = vec![false; size + 1];
    marked[0] = true;
    marked[1] = true;
    marked[2] = true;
    marked
}

pub fn cut_with_a_check(output: &mut [u8], at: usize) -> Option<()> {
    let piece = output.get_mut(at..at + 3)?;
    piece[0] = 1;
    piece[1] = 2;
    piece[2] = 3;
    Some(())
}

pub fn split_with_a_check(output: &mut [u8]) -> Option<u8> {
    let (head, _) = output.split_at_mut_checked(3)?;
    Some(head[0] + head[1] + head[2])
}

// values[0] + values[1] + values[2] in a comment
const NOTE: &str = "values[0] + values[1] + values[2]";

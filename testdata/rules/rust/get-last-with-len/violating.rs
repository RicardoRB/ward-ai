fn last(items: &Vec<u32>) -> Option<&u32> {
    items.get(items.len() - 1)
}

fn last_field(holder: &Holder) -> Option<&u32> {
    holder.items.get(holder.items.len() - 1)
}

struct Holder {
    items: Vec<u32>,
}

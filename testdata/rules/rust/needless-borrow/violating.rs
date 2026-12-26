fn takes(text: &str) -> usize {
    text.len()
}

pub fn measure(name: &str) -> usize {
    takes(&name)
}

pub fn measure_string(name: &String) -> usize {
    takes(&name)
}

pub struct Holder;

impl Holder {
    fn length(&self, bytes: &[u8]) -> usize {
        bytes.len()
    }
}

pub fn bytes(holder: &Holder, data: &[u8]) -> usize {
    holder.length(&data)
}

pub fn annotated(name: &str) -> usize {
    let view: &str = &name;
    view.len()
}

pub fn receiver(name: &str) -> usize {
    (&name).len()
}

pub fn deeper(name: &&str) -> usize {
    takes(&name)
}

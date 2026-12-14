use std::collections::HashMap;

type Handlers = HashMap<String, Vec<(String, Box<dyn Fn(Vec<(u32, String)>) -> Result<Vec<u8>, String>>)>>;

struct Registry {
    handlers: HashMap<String, Vec<(String, Box<dyn Fn(Vec<(u32, String)>) -> Result<Vec<u8>, String>>)>>,
}

fn run(table: &HashMap<String, Vec<(String, Box<dyn Fn(Vec<(u32, String)>) -> Result<Vec<u8>, String>>)>>) {
    let local: HashMap<String, Vec<(String, Box<dyn Fn(Vec<(u32, String)>) -> Result<Vec<u8>, String>>)>> = HashMap::new();
}

fn build() -> HashMap<String, Vec<(String, Box<dyn Fn(Vec<(u32, String)>) -> Result<Vec<u8>, String>>)>> {
    HashMap::new()
}

trait Source {
    fn all(&self) -> HashMap<String, Vec<(String, Box<dyn Fn(Vec<(u32, String)>) -> Result<Vec<u8>, String>>)>>;
}

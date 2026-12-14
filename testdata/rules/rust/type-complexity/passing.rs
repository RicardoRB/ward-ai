use std::collections::HashMap;
use std::error::Error;

type Handlers = HashMap<String, Vec<(String, Box<dyn Fn(Vec<(u32, String)>) -> Result<Vec<u8>, String>>)>>;

struct Registry {
    handlers: Handlers,
}

fn run(table: &Handlers) -> Result<Vec<String>, Box<dyn Error>> {
    let local: Vec<Vec<u8>> = Vec::new();
    Ok(Vec::new())
}

type Table = HashMap<String, Vec<(String, Box<dyn Fn(Vec<(u32, String)>) -> Result<Vec<u8>, String>>)>>;

impl From<HashMap<String, Vec<(String, Box<dyn Fn(Vec<(u32, String)>) -> Result<Vec<u8>, String>>)>>> for Registry {
    fn from(table: HashMap<String, Vec<(String, Box<dyn Fn(Vec<(u32, String)>) -> Result<Vec<u8>, String>>)>>) -> Self {
        Registry { handlers: table }
    }
}

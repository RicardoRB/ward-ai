struct Row {
    name: String,
}

mod limits {
    pub const MOST: u32 = 8;
}

macro_rules! shout {
    ($value:ident) => {
        println!("{}", $value)
    };
    () => {{
        let level = 1;
        println!("{}", level)
    }};
}

fn show(name: &str, count: u32, row: Row) {
    println!("{name} has {count}");
    println!("{}", row.name);
    println!("{}", limits::MOST);
    println!("{} {}", name, count + 1);
    println!("{}", count + 1);
    println!("{}", name.len());
    println!("{} {}", name, row.name);
    println!("{x}", x = count);
    println!("{:.*}", count, name);
    println!("{:1$}", name, count);
    println!("{}", name, count);
    println!("literal only");
    println!("{}", 7);
    let r#type = 3;
    println!("{}", r#type);
    shout!(count);
    shout!();
    let note = "println!(\"{}\", name)";
    // println!("{}", name);
    let _ = note;
}

impl Row {
    fn print(&self) {
        println!("{:p}", self);
    }
}

mod own {
    macro_rules! format {
        ($($rest:tt)*) => {
            String::new()
        };
    }

    pub fn build(name: &str) -> String {
        format!("{}", name)
    }
}

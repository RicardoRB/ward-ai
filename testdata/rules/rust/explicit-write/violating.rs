use std::io::{self, Write};

fn report() {
    write!(io::stdout(), "done").unwrap();
    writeln!(std::io::stderr(), "failed").unwrap();
}

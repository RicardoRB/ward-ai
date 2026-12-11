use std::io::{self, Write};

fn report(out: &mut dyn Write) {
    println!("done");
    writeln!(out, "failed").unwrap();
    writeln!(io::stdout().lock(), "locked").unwrap();
    let text = "write!(io::stdout(), \"done\")";
    // write!(io::stdout(), "done")
    let _ = text;
}

use std::fmt::Write;

fn show(name: &str, count: u32) {
    println!("{} has {}", name, count);
    let line = format!("{:?}", count);
    print!("{0} {0}", name);
    eprint!(r"{}", line);
    eprintln!("{1} then {0}", name, count);
    let _ = format_args!("{:>8}", count);
    let mut out = String::new();
    let _ = write!(out, "{}", name);
    let _ = writeln!(&mut out, "{x} and {}", count, x = 1);
    writeln!(out, "{}", line,).ok();
    let rows = vec![format!("{}", name)];
    let width = 4;
    println!("{:width$} {}", count, name);
    let _ = rows;
    println!("{:width$}", count);
    panic!("{}", name);
}

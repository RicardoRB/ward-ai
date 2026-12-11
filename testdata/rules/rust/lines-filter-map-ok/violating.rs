use std::io::BufRead;

fn flat(input: impl BufRead) -> Vec<String> {
    input.lines().flatten().collect()
}

fn path(input: impl BufRead) -> Vec<String> {
    input.lines().filter_map(Result::ok).collect()
}

fn closure(input: impl BufRead) -> Vec<String> {
    input.lines().filter_map(|line| line.ok()).collect()
}

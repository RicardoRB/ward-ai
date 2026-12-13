fn first() -> u32 {
    1
}

#[cfg(feature = "extra")]
mod extra {
    pub fn helper() {}
}

fn second() -> u32 {
    2
}

#[cfg(test)]
mod tests {
    #[test]
    fn works() {
        let note = "#[cfg(test)] mod tests {}";
        // #[cfg(test)] mod tests {}
        let _ = note;
    }
}

#[cfg(all(test, windows))]
mod windows_tests {
    #[test]
    fn works_on_windows() {}
}

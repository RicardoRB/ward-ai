fn pick(flag: bool) {
    if flag {
        first();
        shared();
    } else {
        second();
        shared();
    }
}

fn chain(a: bool, b: bool) {
    if a {
        first();
        close();
    } else if b {
        second();
        close();
    } else {
        third();
        close();
    }
}

fn bound_elsewhere(a: Option<u32>, total: u32) {
    if let Some(x) = a {
        log(x);
        record(total);
    } else {
        first();
        record(total);
    }
}

fn early(flag: bool) -> Result<(), Error> {
    if flag {
        first();
        store()?;
    } else {
        second();
        store()?;
    }
    Ok(())
}

fn opening(flag: bool) {
    if flag {
        open();
        first();
    } else {
        open();
        second();
    }
}

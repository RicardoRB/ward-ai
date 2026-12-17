fn pick(flag: bool) {
    if flag {
        first();
        shared();
    } else {
        second();
        shared();
    }
}

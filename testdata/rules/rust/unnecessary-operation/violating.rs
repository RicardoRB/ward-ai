fn effects(a: i32) {
    build() + 1;
    a * build();
    (build(), 1);
    [build(), 2];
    -build();
    build().field;
    build() == a;
}

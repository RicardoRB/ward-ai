fn tables() {
    let signed = &[
        -1, -2, -3,
        -4, -5, -6,
    ];
    let same_line = [1, 2 - 3];
    let operator_last = [1, 2 -
        3];
    let bit_and = [1, 2
        & 3];
    let plus = [1, 2
        + 3];
    let repeated = [0; 4];
    let nested = [
        (1
            - 2),
        3,
    ];
    let alone = 1
        - 2;
}

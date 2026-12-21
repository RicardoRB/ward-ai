fn totals(left: u32, right: u32) -> u32 {
    let lhs = left;
    let rhs = right;
    let tx = 1;
    let rx = 2;
    let get = 3;
    let set = 4;
    let abc = 5;
    let abd = 6;
    let first_x = 7;
    let first_y = 8;
    let item = 9;
    let iter = 10;
    let name = 11;
    let rename = 12;
    let names = 13;
    {
        let inner_value = 14;
    }
    let inner_valve = 15;
    let _unused = 16;
    let _unusad = 17;
    lhs + rhs + tx + rx + get + set + abc + abd + first_x + first_y + item + iter + name + rename + names
}

#[cfg(test)]
mod checks {
    fn compares(orange: u32) -> u32 {
        let ornange = orange + 1;
        ornange + orange
    }
}

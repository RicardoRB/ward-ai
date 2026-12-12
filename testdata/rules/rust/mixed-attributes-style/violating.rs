#[inline]
pub fn mixed() {
    #![allow(unused_variables)]
    let unused = 1;
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
}

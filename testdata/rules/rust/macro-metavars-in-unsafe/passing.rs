macro_rules! read_raw {
    ($ptr:expr) => {{
        let pointer = $ptr;
        unsafe { *pointer }
    }};
}
macro_rules! zero {
    () => {
        unsafe { core::mem::zeroed::<u32>() }
    };
}

// unsafe { *$ptr } in a comment
const NOTE: &str = "unsafe { *$ptr }";

macro_rules! delegate {
    ($self:ident.$method:ident($($arg:ident),+)) => {
        unsafe { $self.get_unchecked_mut().$method($($arg),+) }
    };
}

macro_rules! rebind {
    ($($x:ident),*) => { $(
        let mut $x = $x;
        let $x = unsafe { Pin::new_unchecked(&mut $x) };
    )* };
}

macro_rules! project {
    ($($field:tt)+) => {
        unsafe { addr_of_mut!((*me) $(.$field)+) }
    };
}

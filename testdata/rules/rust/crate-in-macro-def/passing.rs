#[macro_export]
macro_rules! shout {
    () => {
        $crate::helper::run()
    };
}

macro_rules! local {
    () => {
        crate::helper::run()
    };
}

fn text() -> &'static str {
    // macro_rules! m { () => { crate::run() }; }
    "macro_rules! m { () => { crate::run() }; }"
}

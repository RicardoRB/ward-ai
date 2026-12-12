#[macro_export]
macro_rules! shout {
    () => {
        crate::helper::run()
    };
}

pub fn walk(step: usize) -> usize {
    (0..10).step_by(1).count() + (0..10).step_by(step).count() + (0..10).step_by(10).count()
}

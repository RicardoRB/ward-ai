fn words(text: &str) -> usize {
    let mut chars = text.chars().peekable();
    let mut total = 0;
    while let Some(c) = chars.next() {
        if chars.peek() == Some(&' ') && c != ' ' {
            total += 1;
        }
    }
    total
}

fn handed_on(text: &str) -> usize {
    let chars = text.chars().peekable();
    consume(chars)
}

fn handed_back(text: &str) -> std::iter::Peekable<std::str::Chars<'_>> {
    let chars = text.chars().peekable();
    chars
}

fn notes() {
    let note = "let mut it = x.iter().peekable();";
    // let mut it = x.iter().peekable();
    let _ = note;
}

trait Skim {
    fn skim(&mut self) -> Option<u32>;
}

impl<I: Iterator<Item = u32>> Skim for std::iter::Peekable<I> {
    fn skim(&mut self) -> Option<u32> {
        self.next_if(|x| *x > 0)
    }
}

fn own_trait() -> Option<u32> {
    let mut r = (0..9).peekable();
    r.skim()
}

fn outside_trait() {
    let mut r = (0..9).peekable();
    r.peeking_take_while(|x| *x < 3);
}

fn through_by_ref() -> Option<u32> {
    let mut r = (0..9).peekable();
    r.by_ref().skim()
}

fn lent() {
    let mut r = (0..9).peekable();
    drain(&mut r);
}

fn lent_by_ref() {
    let mut r = (0..9).peekable();
    drain(r.by_ref());
}

fn lent_to_a_macro() {
    let mut r = (0..9).peekable();
    observe!(&mut r);
}

fn lent_to_a_closure(read: impl Fn(&mut dyn Iterator<Item = u32>)) {
    let mut r = (0..9).peekable();
    read(&mut r);
}

fn in_an_option() -> Option<impl Iterator<Item = u32>> {
    let r = (0..9).peekable();
    Some(r)
}

fn in_a_tuple() -> impl Sized {
    let r = (0..9).peekable();
    (r, 1)
}

fn in_an_array() -> impl Sized {
    let r = (0..9).peekable();
    [r]
}

fn renamed() {
    let r = (0..9).peekable();
    let mut other = r;
    other.peek();
}

fn moved_into_a_closure() -> impl Sized {
    let r = (0..9).peekable();
    move || r
}

fn skimmed_in_a_closure() {
    let mut r = (0..9).peekable();
    let mut step = || r.skim();
    step();
}

fn copied() {
    let r = (0..9).peekable();
    let mut other = r.clone();
    other.peek();
}

fn wrapped() {
    let mut r = Box::new((0..9).peekable());
    r.as_mut().skim();
}

fn peeked_in_an_assert(xs: &[u32]) {
    let mut it = xs.iter().peekable();
    assert_eq!(it.peek(), Some(&&1));
}

fn skimmed_in_an_assert() {
    let mut it = (0..9).peekable();
    assert!(it.skim().is_some());
}

fn given_to_an_outside_macro() {
    let it = (0..9).peekable();
    outside!(it);
}

fn stepped_by_an_outside_macro() {
    let mut it = (0..9).peekable();
    outside!(it.by_ref());
}

fn captured_by_a_format_string() {
    let it = (0..9).peekable();
    println!("{it:?}");
}

fn captured_without_a_format() -> String {
    let it = [1].iter().peekable();
    let count = it.clone().count();
    format!("{count} {it:#?}")
}

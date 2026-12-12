fn build() {
    let items = vec![1, 2, 3];
    println!("{}", items.len());
    let text = format!("{}", items.len());
    assert_eq!(text.len(), 1);
    // vec!{1, 2} and println![x] in a comment
    let note = "vec!{1, 2} and println![x]";
    thread_local! { static COUNT: u32 = 0; }
    let _ = note;
}

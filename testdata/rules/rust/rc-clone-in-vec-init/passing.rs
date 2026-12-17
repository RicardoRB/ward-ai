use std::rc::Rc;

fn shared() {
    let a: Vec<Rc<u32>> = (0..3).map(|_| Rc::new(0)).collect();
    let b = vec![Rc::new(0)];
    let c = vec![0; 3];
    let text = "vec![Rc::new(0); 3]";
    // vec![Rc::new(0); 3]
    let _ = (a, b, c, text);
}

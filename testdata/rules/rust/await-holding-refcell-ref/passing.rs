use std::cell::RefCell;

async fn scoped(cell: &RefCell<Vec<u32>>) {
    {
        let items = cell.borrow();
        let _ = items.len();
    }
    fetch().await;
}

async fn copied(cell: &RefCell<Vec<u32>>) {
    let count = cell.borrow().len();
    fetch().await;
    let _ = count;
}

async fn dropped(cell: &RefCell<Vec<u32>>) {
    let items = cell.borrow_mut();
    drop(items);
    fetch().await;
}

async fn text() {
    let note = "let r = c.borrow(); x.await;";
    // let r = c.borrow(); x.await;
    let _ = note;
}

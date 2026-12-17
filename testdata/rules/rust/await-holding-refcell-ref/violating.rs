use std::cell::RefCell;

async fn read(cell: &RefCell<Vec<u32>>) {
    let items = cell.borrow();
    fetch().await;
    let _ = items.len();
}

async fn write(cell: &RefCell<Vec<u32>>) {
    let mut items = cell.borrow_mut();
    items.push(1);
    pause().await;
}

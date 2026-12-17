use std::task::Context;

fn wake(cx: &mut Context<'_>) {
    cx.waker().clone().wake();
}

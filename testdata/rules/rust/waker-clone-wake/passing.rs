use std::task::Context;

fn wake(cx: &mut Context<'_>) {
    cx.waker().wake_by_ref();
}

fn keep(cx: &mut Context<'_>) -> std::task::Waker {
    cx.waker().clone()
}

fn text() -> &'static str {
    "cx.waker().clone().wake()"
}
// cx.waker().clone().wake()

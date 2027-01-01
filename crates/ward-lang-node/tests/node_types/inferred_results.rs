//! What is inferred for a function that writes no result type.

use super::unsafe_any::{void_reports, void_silent};

const RUN: &str = "declare function accept(value: unknown): void; declare function run<T>(work: () => T): T; declare function fail(): never; declare const box: { value: number }; declare const on: boolean; ";

#[test]
fn a_function_expression_whose_end_is_not_reached_gives_never() {
    void_silent(RUN, &[
        "accept(run(() => { throw new Error('no'); }));",
        "accept(run(() => { box.value = 1; throw new Error('no'); }));",
        "accept(run(() => { if (on) { throw new Error('a'); } else { throw new Error('b'); } }));",
        "accept(run(() => { for (;;) { accept(1); } }));",
        "accept(run(() => { while (true) { switch (box.value) { case 1: break; } } }));",
        "accept(run(function () { throw new Error('no'); }));",
        "accept(run(() => { try { throw new Error('a'); } catch { throw new Error('b'); } }));",
        "accept(run(() => { switch (box.value) { case 1: throw 1; default: throw 2; } }));",
        "accept(run(() => { fail(); }));",
    ]);
}

#[test]
fn a_function_that_can_reach_its_end_or_is_declared_gives_void() {
    void_reports(RUN, &[
        "accept(run(() => { box.value = 1; }));",
        "accept(run(() => { if (on) { throw new Error('no'); } }));",
        "accept(run(() => { for (;;) { if (on) { break; } } }));",
        "accept(run(() => { while (on) { throw 1; } }));",
        "accept(run(() => { try { throw new Error('a'); } catch { box.value = 1; } }));",
        "accept(run(() => { switch (box.value) { case 1: throw 1; default: break; } }));",
        "function stop() { throw new Error('no'); } accept(stop());",
    ]);
}

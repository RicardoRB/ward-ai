//! Each form that a parser reads only after a repair, next to each other one and next to usual
//! code: a repair must change nothing but its own form. Kotlin and Swift repair no text, so their
//! recent and rare forms take that place.

mod csharp;
mod java;
mod kotlin;
mod python;
mod rust;
#[path = "../../../ward-frontend-core/tests/support/forms.rs"]
mod support;
mod swift;
mod typescript;
mod vue;

use ward_frontend::infrastructure::repair_examples::examples;

//! Each form of TypeScript and JavaScript that a parser reads only after a repair, next to each
//! other one and next to usual code: a repair must change nothing but its own form. Vue scripts are
//! read the same way.

#[path = "../../../ward-frontend-core/tests/support/forms.rs"]
mod support;
mod typescript;
mod vue;

use ward_frontend_node::infrastructure::repair_examples::examples;

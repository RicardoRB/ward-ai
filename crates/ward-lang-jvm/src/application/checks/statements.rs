//! The factories of the loop, parameter, condition and throws checks.
use super::typed::{Plain, built, plain, with_limit};
use crate::domain::checks::parameters;
use crate::domain::checks::statements as find;
use ward_analysis_engine::application::rule::{CheckFactory, RuleBody};

pub(super) fn checks() -> Vec<(String, CheckFactory)> {
    let table: [Plain; 13] = [
        ("array-last-parameter", find::array_last_parameter),
        ("applet-constructor", find::applet_constructor),
        ("throws-exception", find::throws_exception),
        ("jumbled-incrementer", find::jumbled_incrementer),
        ("overriding-thread-run", find::overriding_thread_run),
        ("assert-on-parameter", find::assert_on_parameter),
        ("outer-type-filename", find::outer_type_filename),
        ("required-modifiers", find::required_modifiers),
        ("control-body-braces", find::control_body_braces),
        ("volatile-increment", find::volatile_increment),
        ("final-parameters", parameters::final_parameters),
        ("final-local-variable", parameters::final_local_variable),
        ("unnecessary-parentheses", parameters::unnecessary_parentheses),
    ];
    let mut all: Vec<(String, CheckFactory)> =
        table.into_iter().map(|(name, build)| (name.to_owned(), plain(build))).collect();
    all.push(("avoid-reassigning-loop-variables".to_owned(), CheckFactory::new(|body: &RuleBody| {
        let modes = (body.string_or("for-reassign", "deny")?, body.string_or("foreach-reassign", "deny")?);
        built(body, find::avoid_reassigning_loop_variables(modes.0, modes.1))
    })));
    all.push(("if-literal".to_owned(), CheckFactory::new(|body: &RuleBody| {
        built(body, find::if_literal(body.optional_strings("ignore-magic-numbers")?))
    })));
    all.push(("equals-avoid-null".to_owned(), CheckFactory::new(|body: &RuleBody| {
        built(body, find::equals_avoid_null(body.boolean_or("ignore-equals-ignore-case", false)?))
    })));
    all.push(("boolean-operators".to_owned(), with_limit("max", find::boolean_operators)));
    all.push(("unused-formal-parameter".to_owned(), CheckFactory::new(|body: &RuleBody| {
        built(body, parameters::unused_formal_parameter(body.boolean_or("check-all", false)?))
    })));
    all.push(("method-count".to_owned(), CheckFactory::new(|body: &RuleBody| {
        let limits = parameters::MethodLimits {
            total: body.integer("max-total")?,
            private: body.integer("max-private")?,
            package: body.integer("max-package")?,
            protected: body.integer("max-protected")?,
            public: body.integer("max-public")?,
        };
        built(body, parameters::method_count(limits))
    })));
    all
}

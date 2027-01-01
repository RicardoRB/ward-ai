//! The names of one file that stand for the application object, for a response or for what builds
//! the application.

use super::chain::{Chain, Link, sole_chain, type_name};
use super::tables::{APP_TYPES, BUILDER_FACTORIES, BUILDER_TYPES};
use crate::domain::syntax::{child, children, descendants_of, sole_descendant, text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The names that stand for something of the web application.
#[derive(Default)]
pub struct Objects {
    /// Names of application objects: the pipeline, the endpoint builders and what they give back.
    pub apps: BTreeSet<String>,
    /// Names of HTTP responses.
    pub responses: BTreeSet<String>,
    builders: BTreeSet<String>,
    /// `var x = call(..)`, which may make the application.
    made: BTreeSet<String>,
}

impl Objects {
    pub fn of(root: &SyntaxNode, startup: bool) -> Self {
        let mut objects = Objects::default();
        objects.visit(root);
        // In a startup file, what a `var` got from some call is the application when the file runs or
        // configures it as one.
        if startup {
            let mut used = BTreeSet::new();
            configured(root, &objects.made, &mut used);
            objects.apps.extend(used);
        }
        objects
    }

    fn visit(&mut self, node: &SyntaxNode) {
        match node.kind.as_str() {
            "parameter" | "explicit_anonymous_function_parameter" => {
                if let Some((name, written)) = child(node, "identifier").zip(child(node, "type_")) {
                    self.typed(written, text(name));
                }
            }
            "local_variable_declaration" => self.local(node),
            "field_declaration" => self.field(node),
            "primary_expression" if node.children.len() >= 2 => self.lambda_applications(&Chain::of(node)),
            _ => {}
        }
        node.children.iter().for_each(|part| self.visit(part));
    }

    fn typed(&mut self, written: &SyntaxNode, name: String) {
        let Some(kind) = type_name(written) else { return };
        if APP_TYPES.contains(&kind.as_str()) {
            self.apps.insert(name);
        } else if kind == "HttpResponse" {
            self.responses.insert(name);
        } else if BUILDER_TYPES.contains(&kind.as_str()) {
            self.builders.insert(name);
        }
    }

    fn field(&mut self, node: &SyntaxNode) {
        let Some((written, list)) = child(node, "type_").zip(child(node, "variable_declarators")) else { return };
        for name in children(list, "variable_declarator").filter_map(|d| child(d, "identifier")) {
            self.typed(written, text(name));
        }
    }

    fn local(&mut self, node: &SyntaxNode) {
        let written = child(node, "local_variable_type").and_then(|t| child(t, "type_"));
        for declarator in children(node, "local_variable_declarator") {
            let Some(name) = child(declarator, "identifier").map(text) else { continue };
            match (written, child(declarator, "local_variable_initializer")) {
                (Some(written), _) => self.typed(written, name),
                (None, Some(value)) => self.infer(name, value),
                (None, None) => {}
            }
        }
    }

    /// What `var name = value` makes `name`.
    fn infer(&mut self, name: String, value: &SyntaxNode) {
        let Some(chain) = sole_chain(value) else { return };
        let called = chain.links.iter().any(|l| matches!(l, Link::Call(_)));
        if is_builder_factory(&chain) {
            self.builders.insert(name);
        } else if self.application_start(&chain).is_some() || self.on_application(&chain) {
            self.apps.insert(name);
        } else if chain.names("Response") && !called {
            self.responses.insert(name);
        } else if called {
            self.made.insert(name);
        }
    }

    /// The link from which a chain that makes an application itself, as `builder.Build()` or
    /// `WebApplication.Create()`, goes on with it.
    pub fn application_start(&self, chain: &Chain) -> Option<usize> {
        let root = chain.root_name()?;
        let builder = self.builders.contains(&root);
        let factory = is_factory_type(&root);
        chain.calls().find(|(_, method, _)| (method == "Build" && (builder || factory)) || (method == "Create" && factory)).map(|(at, _, _)| at + 1)
    }

    /// Whether the chain starts from an application object and stays on it.
    fn on_application(&self, chain: &Chain) -> bool {
        chain.root_name().is_some_and(|root| self.apps.contains(&root))
            && chain.links.iter().enumerate().all(|(at, link)| match link {
                Link::Member(_, _) => matches!(chain.links.get(at + 1), Some(Link::Call(_))),
                Link::Call(_) => chain.called(at).as_deref() != Some("DescribeApiVersions"),
                Link::Index(_) => false,
            })
    }

    /// The parameter of the lambda given to `Configure`, `Map`, `MapWhen`, `UseWhen` or `UseEndpoints`
    /// is the application: the last lambda of one untyped parameter.
    fn lambda_applications(&mut self, chain: &Chain) {
        let on_app = chain.root_name().is_some_and(|root| self.apps.contains(&root));
        for (at, method, arguments) in chain.calls() {
            let configure = method == "Configure" && !reads_a_property(chain, at);
            if configure || on_app && matches!(method.as_str(), "Map" | "MapWhen" | "UseWhen" | "UseEndpoints") {
                self.apps.extend(arguments.last().and_then(|a| lambda_parameter(a)));
            }
        }
    }
}

fn is_factory_type(name: &str) -> bool {
    matches!(name, "WebApplication" | "WebHost" | "Host")
}

fn is_builder_factory(chain: &Chain) -> bool {
    chain.root_name().is_some_and(|root| is_factory_type(&root))
        && chain.calls().last().is_some_and(|(_, method, _)| BUILDER_FACTORIES.contains(&method.as_str()))
}

/// Whether a member before link `at` is read and not called, as in `builder.Services.Configure(..)`.
fn reads_a_property(chain: &Chain, at: usize) -> bool {
    chain.links[..at.saturating_sub(1)].iter().enumerate().any(|(i, link)| matches!(link, Link::Member(_, _)) && !matches!(chain.links.get(i + 1), Some(Link::Call(_))))
}

fn configured(node: &SyntaxNode, made: &BTreeSet<String>, used: &mut BTreeSet<String>) {
    if node.kind == "primary_expression" && node.children.len() >= 2 {
        let chain = Chain::of(node);
        if let (Some(root), Some(Link::Member(method, _))) = (chain.root_name(), chain.links.first())
            && made.contains(&root)
            && (method.starts_with("Use") || method.starts_with("Map") || method.starts_with("Run"))
        {
            used.insert(root);
        }
    }
    node.children.iter().for_each(|part| configured(part, made, used));
}

/// The single parameter of a lambda that writes no types.
fn lambda_parameter(argument: &SyntaxNode) -> Option<String> {
    let lambda = sole_descendant(argument, "lambda_expression")?;
    let written = child(lambda, "anonymous_function_signature")?.children.first()?;
    if written.kind != "implicit_anonymous_function_signature" {
        return None;
    }
    match descendants_of(written, "implicit_anonymous_function_parameter").as_slice() {
        [only] => child(only, "identifier").map(text),
        _ => None,
    }
}

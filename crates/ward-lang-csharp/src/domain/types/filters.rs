//! What a file says about an antiforgery validation filter for the whole application. It counts
//! only where it surely runs: a direct statement, or the expression, of the options lambda of
//! `AddControllersWithViews`, `AddMvc`, `AddControllers` or `Configure<MvcOptions>`, or of
//! `RegisterGlobalFilters` of MVC 5, with no condition and no `return` before it.

use crate::domain::syntax::{child, children, descendants_of, text};
use ward_analysis_api::domain::ir::SyntaxNode;

/// The calls whose lambda configures the filters of the application.
const CONFIGURING: [&str; 4] = ["AddControllersWithViews", "AddMvc", "AddControllers", "Configure<MvcOptions>"];

/// The two filter attributes of the frameworks that validate the token.
const VALIDATING: [&str; 2] = ["AutoValidateAntiforgeryTokenAttribute", "ValidateAntiForgeryTokenAttribute"];

/// The kinds of node under which a call may not run.
const DECIDED: [&str; 8] = ["selection_statement", "if_statement", "iteration_statement", "try_statement", "conditional_expression", "lambda_expression", "anonymous_method_expression", "local_function_declaration"];

/// How an application is started.
const HOSTS: [&str; 5] = ["WebApplication.Create", "Host.CreateDefaultBuilder(", "Host.CreateApplicationBuilder(", "newHostBuilder(", "newWebHostBuilder("];

/// The usings that make a file a test.
const TESTING: [&str; 3] = ["Xunit", "NUnit.Framework", "Microsoft.VisualStudio.TestTools.UnitTesting"];

/// What one file says about the filter.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Filters {
    /// It adds the filter.
    pub adds: bool,
    /// It takes filters away.
    pub removes: bool,
    /// It starts an application.
    pub hosts: bool,
    /// It starts more than one.
    pub several: bool,
}

impl Filters {
    pub(super) fn of(tree: &SyntaxNode) -> Self {
        if descendants_of(tree, "using_directive").iter().any(|using| child(using, "namespace_or_type_name").is_some_and(|name| TESTING.contains(&text(name).as_str()))) {
            return Self::default();
        }
        let written = text(tree);
        let hosts: usize = HOSTS.iter().map(|host| written.matches(host).count()).sum();
        let removes = ["Filters.Clear(", "Filters.Remove", "filters.Clear(", "filters.Remove"].iter().any(|taken| written.contains(taken));
        Self { adds: adds(tree), removes, hosts: hosts > 0, several: hosts > 1 }
    }
}

/// Whether some call that surely runs adds the filter.
fn adds(node: &SyntaxNode) -> bool {
    if node.kind == "statement_list" {
        return until_a_return(node).any(adds);
    }
    if configures(node) || registers_globally(node) {
        return true;
    }
    !is_decided(node) && node.children.iter().any(adds)
}

/// Whether what is under `node` may not run; the grammar wraps every expression in the conditional
/// one, which decides only with its parts.
fn is_decided(node: &SyntaxNode) -> bool {
    DECIDED.contains(&node.kind.as_str()) && node.children.len() > 1 || matches!(node.kind.as_str(), "selection_statement" | "iteration_statement" | "try_statement")
}

/// The statements of a list up to the first that may return.
fn until_a_return(list: &SyntaxNode) -> impl Iterator<Item = &SyntaxNode> {
    list.children.iter().take_while(|statement| !returns(statement))
}

fn returns(node: &SyntaxNode) -> bool {
    node.kind == "return_statement" || !matches!(node.kind.as_str(), "lambda_expression" | "local_function_declaration") && node.children.iter().any(returns)
}

/// A call that configures the options with a lambda that adds the filter.
fn configures(node: &SyntaxNode) -> bool {
    let Some((callee, arguments)) = call(node) else { return false };
    let callee = text(callee);
    let configuring = CONFIGURING.iter().any(|name| callee == *name || callee.ends_with(&format!(".{name}")));
    configuring && arguments.into_iter().filter_map(lambda_body).any(|body| body_adds(body, None))
}

fn lambda_body(argument: &SyntaxNode) -> Option<&SyntaxNode> {
    descendants_of(argument, "lambda_expression").into_iter().max_by_key(|lambda| lambda.span.end_offset() - lambda.span.start_offset()).and_then(|lambda| lambda.children.last())
}

/// `RegisterGlobalFilters(GlobalFilterCollection filters)`.
fn registers_globally(node: &SyntaxNode) -> bool {
    if node.kind != "method_declaration" || !child(node, "member_name").is_some_and(|name| text(name) == "RegisterGlobalFilters") {
        return false;
    }
    let parameter = child(node, "parameter_list").and_then(|list| children(list, "parameter").next());
    let collection = parameter.filter(|one| child(one, "type_").is_some_and(|ty| text(ty).ends_with("GlobalFilterCollection")));
    let name = collection.and_then(|one| child(one, "identifier")).map(text);
    name.is_some_and(|name| child(node, "method_body").is_some_and(|body| body_adds(body, Some(&name))))
}

/// Whether a direct statement of the body, or the expression it is, adds the filter to `.Filters`,
/// or to the collection `global`.
fn body_adds(body: &SyntaxNode, global: Option<&str>) -> bool {
    let block = if body.kind == "block" { Some(body) } else { child(body, "block") };
    let Some(block) = block else { return is_registration(sole(body), global) };
    child(block, "statement_list").is_some_and(|list| until_a_return(list).any(|statement| direct(statement).is_some_and(|call| is_registration(call, global))))
}

/// The call that a statement is, when it is a statement of its own and no other.
fn direct(statement: &SyntaxNode) -> Option<&SyntaxNode> {
    let statement = sole(statement);
    (statement.kind == "expression_statement").then(|| statement.children.first().map(sole)).flatten()
}

fn sole(mut node: &SyntaxNode) -> &SyntaxNode {
    while let [only] = node.children.as_slice() {
        node = only;
    }
    node
}

/// The callee and the arguments of a call.
fn call(node: &SyntaxNode) -> Option<(&SyntaxNode, Vec<&SyntaxNode>)> {
    let [callee, open, rest @ ..] = node.children.as_slice() else { return None };
    if node.kind != "primary_expression" || text(open) != "(" {
        return None;
    }
    let arguments = rest.iter().find(|list| list.kind == "argument_list").map(|list| children(list, "argument").collect()).unwrap_or_default();
    Some((callee, arguments))
}

/// `….Filters.Add(new X())`, `….Filters.Add(typeof(X))` or `….Filters.Add<X>()`, where `X` is one
/// of the two attributes.
fn is_registration(node: &SyntaxNode, global: Option<&str>) -> bool {
    let Some((callee, arguments)) = call(node) else { return false };
    let [receiver, dot, name, generic @ ..] = callee.children.as_slice() else { return false };
    let receiver = text(receiver);
    let filters = global.map_or_else(|| receiver.ends_with(".Filters"), |collection| receiver == collection);
    if text(dot) != "." || text(name) != "Add" || !filters {
        return false;
    }
    let argument = arguments.first().map(|one| text(one)).unwrap_or_default();
    let written = match generic.first().and_then(|list| child(list, "type_argument")) {
        Some(typed) => text(typed),
        None => argument.strip_prefix("new").or_else(|| argument.strip_prefix("typeof(")).unwrap_or_default().to_owned(),
    };
    let name = written.split(['(', ')', '{']).next().unwrap_or_default().trim_start_matches("global::");
    let name = name.strip_prefix("Microsoft.AspNetCore.Mvc.").or_else(|| name.strip_prefix("System.Web.Mvc.")).unwrap_or(name);
    VALIDATING.contains(&name)
}

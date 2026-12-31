//! What the type facts add to what a file declares: the callee of a call and the members of a
//! class or a value.
use super::callee::Args;
use super::instances::has_type_parameter;
use super::scopes::declarations_of_file;
use super::visibility::{File, Lookup};
use super::child;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{CallTarget, FieldRef, TypeMembers};
use ward_analysis_engine::domain::check::{text, visits};

impl<'a> File<'a> {
    /// Whether the facts of `class` show that the supertypes `written`, which the file does not
    /// declare, give it no member that the call reaches.
    pub(super) fn facts_rule_out(&self, class: &SyntaxNode, written: &[Option<String>], call: &Lookup<'_>) -> bool {
        let top = declarations_of_file(self.root).any(|d| std::ptr::eq(d, class));
        let Some(members) = self.types.members_of(&class.span).filter(|_| top) else { return false };
        let listed = |name: &str| members.ancestors.iter().any(|a| a.name.rsplit('.').next() == Some(name));
        !members.unreadable_ancestor
            && written.iter().all(|name| name.as_deref().is_some_and(listed))
            && !self.inherits_one_that_may_take(members, call)
    }

    /// Whether the project declares one of the ancestors in another file.
    fn has_other_file_ancestor(&self, members: &TypeMembers) -> bool {
        members.project_ancestors.iter().any(|name| !self.own.contains(name))
    }

    /// Whether an inherited member may take the call. What is stored of a class of another file
    /// does not say which parameter is a `vararg`, so there any member of the name may.
    fn inherits_one_that_may_take(&self, members: &TypeMembers, call: &Lookup<'_>) -> bool {
        if self.has_other_file_ancestor(members) {
            return holds(&members.inherited_methods, &members.inherited_fields, call.name)
                || members.unresolved_names.iter().any(|name| name == call.name);
        }
        members.inherited_methods.iter().any(|method| method.name == call.name && takes(method, call.args))
    }

    /// Whether the facts show that the type `written`, the receiver of the extension at the end of
    /// `place`, has no member called `name`: it and all its ancestors are read, and none holds a
    /// function or a property of the name, read or left out.
    pub(super) fn receiver_lacks(&self, written: &SyntaxNode, simple: &str, place: (&SyntaxNode, &[&SyntaxNode]), name: &str) -> bool {
        let (extension, above) = place;
        // The facts are only asked for a type written at the top level, where no expression
        // around it can answer for it.
        if !is_top_level(above) || self.aliases.contains(simple) || has_type_parameter(extension, simple) {
            return false;
        }
        let Some(user) = visits(written, &|kind| kind == "userType").first().map(|visit| visit.node) else { return false };
        self.types.members_of(&user.span).is_some_and(|members| {
            !members.unreadable_ancestor
                && !holds(&members.methods, &members.fields, name)
                && !holds(&members.inherited_methods, &members.inherited_fields, name)
                && !members.unresolved_names.iter().any(|unread| unread == name)
        })
    }

    /// Whether a value with these members may have a member called `name`.
    pub(super) fn may_have(&self, members: &TypeMembers, name: &str) -> bool {
        members.unreadable_ancestor
            || members.unresolved_methods > 0
            || self.has_other_file_ancestor(members)
            || members.methods.iter().chain(members.inherited_methods.iter()).any(|method| method.name == name)
    }

    /// Whether the type `written`, called `name`, of an extension that the facts do not describe
    /// can be taken for one of a library: the extension is at the top level, where the facts are
    /// asked, and the type is written by the one name of its own, not as a nested type, a type
    /// parameter with a bound, a type alias or an import alias.
    pub(super) fn is_library_receiver(&self, written: &SyntaxNode, name: &str, place: (&SyntaxNode, &[&SyntaxNode])) -> bool {
        let (extension, above) = place;
        let renamed = |(simple, path): &(String, String)| simple == name && path.rsplit('.').next() != Some(name);
        let user = visits(written, &|kind| kind == "userType").first().map(|visit| visit.node);
        let qualified = user.is_some_and(|user| user.children.iter().filter(|part| part.kind == "simpleUserType").count() > 1);
        is_top_level(above) && !qualified && !self.aliases.contains(name) && !self.imports.iter().any(renamed) && !has_bound(extension, name)
    }

    /// Whether the facts describe the type `written` at all.
    pub(super) fn has_facts(&self, written: &SyntaxNode) -> bool {
        let user = visits(written, &|kind| kind == "userType").first().map(|visit| visit.node);
        user.is_some_and(|user| self.types.members_of(&user.span).is_some())
    }

    /// The call target of the facts at `call`, when it is the one of the name `callee`.
    pub(super) fn target_of(&self, call: &SyntaxNode, callee: &str) -> Option<&'a CallTarget> {
        let target = self.types.call_target(&call.span)?;
        let declaring = target.declaring_type.as_ref().and_then(|t| t.name.rsplit('.').next());
        let constructed = target.name == "<init>" && declaring == Some(callee);
        (target.name == callee || constructed).then_some(target)
    }
}

/// Whether nothing but the file is around a declaration with the ancestors `above`.
fn is_top_level(above: &[&SyntaxNode]) -> bool {
    above.iter().all(|node| matches!(node.kind.as_str(), "kotlinFile" | "topLevelObject"))
}

/// Whether `name` is a type parameter of `node` that a bound, written there or in a `where`
/// clause, gives the members of another type.
fn has_bound(node: &SyntaxNode, name: &str) -> bool {
    let parameters = visits(node, &|kind| kind == "typeParameter");
    let declared = parameters.iter().find(|p| child(p.node, "simpleIdentifier").is_some_and(|n| text(n) == name));
    declared.is_some_and(|p| child(p.node, "type").is_some() || child(node, "typeConstraints").is_some())
}

/// Whether there is a function, a field or a property getter that `name` may call.
fn holds(methods: &[CallTarget], fields: &[FieldRef], name: &str) -> bool {
    let mut letters = name.chars();
    let getter: String = letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default();
    let getter = format!("get{getter}");
    methods.iter().any(|m| m.name == name || m.name == getter) || fields.iter().any(|field| field.name == name)
}

/// Whether the facts' method takes the arguments of the call.
pub(super) fn takes(method: &CallTarget, args: &Args) -> bool {
    let count = args.count();
    method.parameters.len() == count || (method.is_varargs && count + 1 >= method.parameters.len())
}

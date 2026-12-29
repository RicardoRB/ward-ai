//! What the type facts add to what a file declares: the callee of a call and the members of a
//! class or a value.
use super::callee::Args;
use super::scopes::declarations_of_file;
use super::visibility::{File, Lookup};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{CallTarget, TypeMembers};

impl<'a> File<'a> {
    /// Whether the facts of `class` show that the supertypes `written`, which the file does not
    /// declare, give it no member that the call reaches.
    pub(super) fn facts_rule_out(&self, class: &SyntaxNode, written: &[Option<String>], call: &Lookup<'_>) -> bool {
        let top = declarations_of_file(self.root).any(|d| std::ptr::eq(d, class));
        let Some(members) = self.types.members_of(&class.span).filter(|_| top) else { return false };
        let listed = |name: &str| members.ancestors.iter().any(|a| a.name.rsplit('.').next() == Some(name));
        !members.unreadable_ancestor
            && written.iter().all(|name| name.as_deref().is_some_and(listed))
            && !self.has_other_file_ancestor(members)
            && !members.inherited_methods.iter().any(|method| method.name == call.name && takes(method, call.args))
    }

    /// Whether the project declares one of the ancestors in another file, whose stored members
    /// may miss some or misread a `vararg`.
    fn has_other_file_ancestor(&self, members: &TypeMembers) -> bool {
        members.project_ancestors.iter().any(|name| !self.own.contains(name))
    }

    /// Whether a value with these members may have a member called `name`.
    pub(super) fn may_have(&self, members: &TypeMembers, name: &str) -> bool {
        members.unreadable_ancestor
            || members.unresolved_methods > 0
            || self.has_other_file_ancestor(members)
            || members.methods.iter().chain(members.inherited_methods.iter()).any(|method| method.name == name)
    }

    /// The call target of the facts at `call`, when it is the one of the name `callee`.
    pub(super) fn target_of(&self, call: &SyntaxNode, callee: &str) -> Option<&'a CallTarget> {
        let target = self.types.call_target(&call.span)?;
        let declaring = target.declaring_type.as_ref().and_then(|t| t.name.rsplit('.').next());
        let constructed = target.name == "<init>" && declaring == Some(callee);
        (target.name == callee || constructed).then_some(target)
    }
}

/// Whether the facts' method takes the arguments of the call.
fn takes(method: &CallTarget, args: &Args) -> bool {
    let count = args.count();
    method.parameters.len() == count || (method.is_varargs && count + 1 >= method.parameters.len())
}

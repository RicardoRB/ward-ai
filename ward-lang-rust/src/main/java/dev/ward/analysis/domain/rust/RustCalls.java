package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.domain.types.TypeRef;
import java.util.List;
import java.util.Optional;

/**
 * Resolves method calls, associated and free function calls and macro invocations of one file: a
 * method of a type the file defines, a std method, a function of the file, or a std function.
 * Anything else, such as a method of another crate or a trait, resolves to nothing.
 */
final class RustCalls {
  private final RustFileIndex index;
  private final RustLocalMethods locals;
  private final RustFunctionCalls functions;
  private final RustMacros macros;
  private final RustInference inference;

  RustCalls(final RustFileIndex index, final RustTypeReader reader, final RustInference inference) {
    this.index = index;
    this.inference = inference;
    this.locals = new RustLocalMethods(index, reader);
    this.functions = new RustFunctionCalls(index, reader, locals, inference);
    this.macros = new RustMacros(index, inference);
  }

  /**
   * A resolved call.
   *
   * @param declaring the type the method was looked up on, or {@link RustFunctionCalls#FREE}
   * @param name the method or function name
   * @param returns the return type, or null when the call is known but its result is not
   * @param isStatic whether it is an associated or free function
   */
  record Resolved(TypeRef declaring, String name, TypeRef returns, boolean isStatic) {}

  /** The return type of the method call {@code kids}, or null. */
  TypeRef method(final List<SyntaxNode> kids, final RustInference.Site site) {
    final Resolved found = resolveMethod(kids, site);
    return found == null ? null : found.returns();
  }

  /** The return type of the call {@code kids} of a path, or null. */
  TypeRef call(final List<SyntaxNode> kids, final RustInference.Site site) {
    final Resolved found = resolveCall(kids, site);
    return found == null ? null : found.returns();
  }

  /** The call {@code callee(args)} of a path. */
  Resolved resolveCall(final List<SyntaxNode> kids, final RustInference.Site site) {
    return functions.resolveCall(kids, site);
  }

  /** The type of a macro invocation, or null. */
  TypeRef macro(final SyntaxNode macro, final RustInference.Site site) {
    return macros.macro(macro, site);
  }

  /** The method call {@code receiver.name(args)}, resolved on the type of its receiver. */
  Resolved resolveMethod(final List<SyntaxNode> kids, final RustInference.Site site) {
    final TypeRef receiver = inference.type(kids.get(0), site);
    if (receiver == null) {
      return null;
    }
    final SyntaxNode segment = kids.get(2);
    final String name = RustPaths.name(segment);
    final TypeRef self = RustTypes.peel(receiver);
    final boolean turbofish = RustTrees.child(segment, RustKinds.GENERIC_ARGS) != null;
    final TypeRef result = turbofish ? null : returnOf(receiver, self, name, kids, site);
    return new Resolved(self, name, result, false);
  }

  private TypeRef returnOf(
      final TypeRef receiver,
      final TypeRef self,
      final String name,
      final List<SyntaxNode> kids,
      final RustInference.Site site
  ) {
    if (locals.isLocal(self.name())) {
      return locals.method(self, name);
    }
    if (index.blocked.contains(name)) {
      return null;
    }
    final List<SyntaxNode> arguments = RustArguments.of(kids);
    if (("get".equals(name) || "get_mut".equals(name)) && RustTypes.isSequence(self)) {
      return element(self, name, arguments, site);
    }
    return RustStdTable.method(receiver, name, RustArguments.types(arguments, inference, site))
        .orElse(null);
  }

  /** {@code get} and {@code get_mut} on a sequence: an element by an integer, a slice by a range. */
  private TypeRef element(
      final TypeRef self,
      final String name,
      final List<SyntaxNode> arguments,
      final RustInference.Site site
  ) {
    final Optional<TypeRef> element = RustTypes.argument(self, 0);
    if (element.isEmpty() || arguments.size() != 1) {
      return null;
    }
    final boolean mutable = "get_mut".equals(name);
    final TypeRef found;
    if (RustOperands.isRange(arguments.get(0))) {
      found = RustTypes.generic(RustTypes.SLICE, List.of(element.get()));
    } else if (inference.operators().isIndexNumber(arguments.get(0), site)) {
      found = element.get();
    } else {
      return null;
    }
    return RustTypes.generic("Option", List.of(RustTypes.reference(found, mutable)));
  }
}

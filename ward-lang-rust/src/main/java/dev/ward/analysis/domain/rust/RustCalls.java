package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.domain.types.TypeRef;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Optional;

/**
 * Resolves method calls, associated and free function calls and macro invocations of one file: a
 * method of a type the file defines, a std method, a function of the file, or a std function.
 * Anything else, such as a method of another crate or a trait, resolves to nothing.
 */
final class RustCalls {
  /** The declaring type of a call to a free function of the file. */
  static final String FREE = "<fn>";

  /**
   * A resolved call.
   *
   * @param declaring the type the method was looked up on, or {@link #FREE}
   * @param name the method or function name
   * @param returns the return type, or null when the call is known but its result is not
   * @param isStatic whether it is an associated or free function
   */
  record Resolved(TypeRef declaring, String name, TypeRef returns, boolean isStatic) {}

  private static final Map<String, String> FORMATS =
      Map.ofEntries(
          Map.entry("format", "String"),
          Map.entry("matches", "bool"),
          Map.entry("line", "u32"),
          Map.entry("column", "u32")
      );
  private static final String VEC = "vec";

  private final RustFileIndex index;
  private final RustTypeReader reader;
  private final RustInference inference;

  RustCalls(final RustFileIndex index, final RustTypeReader reader, final RustInference inference) {
    this.index = index;
    this.reader = reader;
    this.inference = inference;
  }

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
    if (isLocal(self.name())) {
      return localMethod(self, name);
    }
    if (index.blocked.contains(name)) {
      return null;
    }
    if (("get".equals(name) || "get_mut".equals(name)) && RustTypes.isSequence(self)) {
      return element(self, name, arguments(kids), site);
    }
    return RustStdTable.method(receiver, name, argumentTypes(arguments(kids), site)).orElse(null);
  }

  private boolean isLocal(final String name) {
    final RustFileIndex.LocalType type = index.types.get(name);
    return type != null && !RustStdTable.knows(name) && !index.isAmbiguous(name)
        && type.alias() == null;
  }

  private TypeRef localMethod(final TypeRef self, final String name) {
    final RustFileIndex.Function function = function(self.name(), name);
    if (function != null) {
      return returnOf(function);
    }
    if (index.methods.getOrDefault(self.name(), Map.of()).containsKey(name)) {
      return null;
    }
    return switch (name) {
      case "clone" -> cloneable(self.name()) ? self : null;
      case "to_string" -> RustTypes.named("String");
      default -> null;
    };
  }

  private boolean cloneable(final String name) {
    return index.types.get(name).cloneable() || index.cloneImpls.contains(name);
  }

  private RustFileIndex.Function function(final String owner, final String name) {
    final RustFileIndex.Function found = index.methods.getOrDefault(owner, Map.of()).get(name);
    return found == null || index.isAmbiguous(owner + "::" + name) ? null : found;
  }

  private TypeRef returnOf(final RustFileIndex.Function function) {
    final SyntaxNode written = RustTrees.child(function.node(), "functionReturnType");
    if (written == null) {
      return RustTypes.generic(RustTypes.TUPLE, List.of());
    }
    final TypeRef owner = function.implType() == null
        ? null
        : reader.known(function.implType(), null).orElse(null);
    return reader.known(RustTrees.child(written, "type_"), owner).orElse(null);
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
    if (RustOperands.isRange(arguments.get(0))) {
      return option(
          RustTypes.reference(RustTypes.generic(RustTypes.SLICE, List.of(element.get())), mutable)
      );
    }
    return inference.operators().isIndexNumber(arguments.get(0), site)
        ? option(RustTypes.reference(element.get(), mutable))
        : null;
  }

  private static TypeRef option(final TypeRef inner) {
    return RustTypes.generic("Option", List.of(inner));
  }

  /** The call {@code callee(args)} of a path. */
  Resolved resolveCall(final List<SyntaxNode> kids, final RustInference.Site site) {
    final SyntaxNode callee = kids.get(0).children().get(0);
    if (!"pathExpression".equals(callee.kind()) || RustPaths.hasGenerics(callee)) {
      return null;
    }
    final List<String> names = RustPaths.names(callee);
    if (names.isEmpty()) {
      return null;
    }
    final List<TypeRef> args = argumentTypes(arguments(kids), site);
    return names.size() == 1 ? simple(names.get(0), args, kids, site)
        : qualified(names, args, site);
  }

  private Resolved simple(
      final String name,
      final List<TypeRef> args,
      final List<SyntaxNode> kids,
      final RustInference.Site site
  ) {
    if (site.function() != null && inference.isBound(name, kids.get(0), site)) {
      return null;
    }
    final RustFileIndex.Function function = index.functions.get(name);
    if (function != null) {
      final TypeRef result = index.isAmbiguous("fn " + name) ? null : returnOf(function);
      return new Resolved(RustTypes.named(FREE), name, result, true);
    }
    final RustFileIndex.LocalType local = index.types.get(name);
    if (local != null) {
      final TypeRef type = reader.resolve(List.of(name), List.of(), site.self(), 0);
      return new Resolved(type, name, RustTypes.UNKNOWN.equals(type.name()) ? null : type, true);
    }
    final Optional<TypeRef> std = index.imports.containsKey(name)
        ? Optional.empty()
        : RustStdTable.function(name, args);
    return std.map(type -> new Resolved(RustTypes.named("Prelude"), name, type, true)).orElse(null);
  }

  private Resolved qualified(
      final List<String> names,
      final List<TypeRef> args,
      final RustInference.Site site
  ) {
    final String function = names.get(names.size() - 1);
    final TypeRef owner = reader.resolve(
        names.subList(0, names.size() - 1),
        List.of(),
        site.self(),
        0
    );
    if (RustTypes.UNKNOWN.equals(owner.name())) {
      return null;
    }
    if (isLocal(owner.name())) {
      final RustFileIndex.Function found = function(owner.name(), function);
      return new Resolved(owner, function, found == null ? null : returnOf(found), true);
    }
    return new Resolved(
        owner,
        function,
        RustStdTable.function(owner.name() + "::" + function, args).orElse(null),
        true
    );
  }

  /** The type of a macro invocation, or null. */
  TypeRef macro(final SyntaxNode macro, final RustInference.Site site) {
    final SyntaxNode path = RustTrees.child(macro, "simplePath");
    final List<SyntaxNode> segments = RustTrees.children(path, "simplePathSegment");
    if (segments.size() != 1 || index.macros.contains(RustTrees.text(segments.get(0)))) {
      return null;
    }
    final String name = RustTrees.text(segments.get(0));
    if (VEC.equals(name)) {
      final SyntaxNode tokens = RustTrees.child(macro, "delimTokenTree");
      final List<SyntaxNode> items = tokens == null ? List.of() : RustTrees.children(
          tokens,
          RustKinds.EXPRESSION
      );
      final TypeRef item = items.isEmpty() ? null : inference.type(items.get(0), site);
      return RustTypes.generic("Vec", List.of(RustOperands.orUnknown(item)));
    }
    return FORMATS.containsKey(name) ? RustTypes.named(FORMATS.get(name)) : null;
  }

  /** The argument expressions of a call node {@code kids}. */
  static List<SyntaxNode> arguments(final List<SyntaxNode> kids) {
    for (final SyntaxNode kid : kids) {
      if (RustKinds.CALL_PARAMS.equals(kid.kind())) {
        return RustTrees.children(kid, RustKinds.EXPRESSION);
      }
    }
    return List.of();
  }

  private List<TypeRef> argumentTypes(
      final List<SyntaxNode> arguments,
      final RustInference.Site site
  ) {
    final List<TypeRef> types = new ArrayList<>();
    arguments.forEach(
        argument -> types.add(RustOperands.orUnknown(inference.type(argument, site)))
    );
    return List.copyOf(types);
  }
}

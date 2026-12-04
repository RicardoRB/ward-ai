package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.domain.types.TypeRef;
import java.util.List;
import java.util.Optional;

/** Resolves the call {@code callee(args)} of a path: a free function, a constructor or std. */
final class RustFunctionCalls {
  /** The declaring type of a call to a free function of the file. */
  static final String FREE = "<fn>";

  private static final int SINGLE = 1;

  private final RustFileIndex index;
  private final RustTypeReader reader;
  private final RustLocalMethods locals;
  private final RustInference inference;

  RustFunctionCalls(
      final RustFileIndex index,
      final RustTypeReader reader,
      final RustLocalMethods locals,
      final RustInference inference
  ) {
    this.index = index;
    this.reader = reader;
    this.locals = locals;
    this.inference = inference;
  }

  /** The call {@code callee(args)} of a path. */
  RustCalls.Resolved resolveCall(final List<SyntaxNode> kids, final RustInference.Site site) {
    final SyntaxNode callee = kids.get(0).children().get(0);
    if (!"pathExpression".equals(callee.kind()) || RustPaths.hasGenerics(callee)) {
      return null;
    }
    final List<String> names = RustPaths.names(callee);
    if (names.isEmpty()) {
      return null;
    }
    final List<TypeRef> args = RustArguments.types(RustArguments.of(kids), inference, site);
    return names.size() == SINGLE ? simple(names.get(0), args, kids, site)
        : qualified(names, args, site);
  }

  private RustCalls.Resolved simple(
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
      final TypeRef result = index.isAmbiguous("fn " + name) ? null : locals.returnOf(function);
      return new RustCalls.Resolved(RustTypes.named(FREE), name, result, true);
    }
    if (index.types.containsKey(name)) {
      final TypeRef type = reader.resolve(List.of(name), List.of(), site.self(), 0);
      final TypeRef result = RustTypes.UNKNOWN.equals(type.name()) ? null : type;
      return new RustCalls.Resolved(type, name, result, true);
    }
    final Optional<TypeRef> std = index.imports.containsKey(name)
        ? Optional.empty()
        : RustStdTable.function(name, args);
    return std.map(type -> new RustCalls.Resolved(RustTypes.named("Prelude"), name, type, true))
        .orElse(null);
  }

  private RustCalls.Resolved qualified(
      final List<String> names,
      final List<TypeRef> args,
      final RustInference.Site site
  ) {
    final String function = names.get(names.size() - 1);
    final TypeRef owner =
        reader.resolve(names.subList(0, names.size() - 1), List.of(), site.self(), 0);
    if (RustTypes.UNKNOWN.equals(owner.name())) {
      return null;
    }
    if (locals.isLocal(owner.name())) {
      final RustFileIndex.Function found = locals.function(owner.name(), function);
      return new RustCalls.Resolved(
          owner,
          function,
          found == null ? null : locals.returnOf(found),
          true
      );
    }
    final TypeRef std = RustStdTable.function(owner.name() + "::" + function, args).orElse(null);
    return new RustCalls.Resolved(owner, function, std, true);
  }
}

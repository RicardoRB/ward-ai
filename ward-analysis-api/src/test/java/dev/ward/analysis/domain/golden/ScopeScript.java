package dev.ward.analysis.domain.golden;

import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.scope.BindingFlag;
import dev.ward.analysis.domain.scope.BindingKind;
import dev.ward.analysis.domain.scope.ClassScopes;
import dev.ward.analysis.domain.scope.ImportOrigin;
import dev.ward.analysis.domain.scope.ReferenceAccess;
import dev.ward.analysis.domain.scope.ScopeBuilder;
import dev.ward.analysis.domain.scope.ScopeDump;
import dev.ward.analysis.domain.scope.ScopeKind;
import dev.ward.analysis.domain.scope.UnitScopes;
import java.util.Arrays;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.function.Consumer;
import java.util.stream.Collectors;

/** Runs one scope scenario on the real builder and returns the dump text. */
final class ScopeScript {
  private static final String NONE = "-";

  private final Map<String, Consumer<Words>> commands = new HashMap<>();
  private ScopeBuilder builder;
  private Set<String> builtins = Set.of();

  private ScopeScript() {
    commands.put("unit", w -> builder = unit(w));
    commands.put("open", w -> builder.open(kind(w.next()), at(w.next())));
    commands.put("close", w -> builder.close());
    commands.put("mark-open", w -> builder.markOpen(w.nextInt()));
    commands.put("builtins", w -> builtins = Set.of(w.next().split(",")));
    commands.put("declare", this::declare);
    commands.put("import", this::declareImport);
    commands.put("reference", this::reference);
  }

  static String run(final List<String> lines) {
    final ScopeScript script = new ScopeScript();
    for (final String line : lines) {
      final Words words = Words.of(line);
      script.commands.get(words.next()).accept(words);
    }
    final UnitScopes built = script.builder.build();
    return ScopeDump.of(script.builtins.isEmpty() ? built : built.withBuiltins(script.builtins));
  }

  private void declare(final Words w) {
    final String name = w.next();
    final BindingKind kind = BindingKind.valueOf(w.next().toUpperCase(Locale.ROOT));
    builder.declare(name, kind, at(w.next()), flags(w.next()));
  }

  private void declareImport(final Words w) {
    final String name = w.next();
    final Span site = at(w.next());
    final String specifier = w.next();
    final String member = w.next();
    final ImportOrigin origin = new ImportOrigin(
        specifier,
        NONE.equals(member) ? "" : member,
        site
    );
    builder.declareImport(name, site, origin, flags(w.next()));
  }

  private void reference(final Words w) {
    final String name = w.next();
    final Span span = at(w.next());
    builder.reference(name, span, ReferenceAccess.valueOf(w.next().toUpperCase(Locale.ROOT)));
  }

  private static ScopeBuilder unit(final Words w) {
    final int endLine = w.nextInt();
    final int endOffset = w.nextInt();
    final ClassScopes classes = ClassScopes.valueOf(w.next().toUpperCase(Locale.ROOT));
    return new ScopeBuilder(new Span(1, 1, endLine, 1, 0, endOffset), classes);
  }

  private static ScopeKind kind(final String word) {
    return ScopeKind.valueOf(word.toUpperCase(Locale.ROOT));
  }

  private static Span at(final String position) {
    final String[] parts = position.split(":");
    final int offset = Integer.parseInt(parts[parts.length - 1]);
    final int line = parts.length > 1 ? Integer.parseInt(parts[0]) : 1;
    return new Span(line, offset + 1, line, offset + 2, offset, offset + 1);
  }

  private static Set<BindingFlag> flags(final String word) {
    if (NONE.equals(word)) {
      return Set.of();
    }
    return Arrays.stream(word.split(","))
        .map(name -> BindingFlag.valueOf(name.toUpperCase(Locale.ROOT).replace('-', '_')))
        .collect(Collectors.toCollection(HashSet::new));
  }
}

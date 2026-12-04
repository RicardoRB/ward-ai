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
  private static final String UNIT = "unit";

  private final Map<String, Consumer<String[]>> commands = new HashMap<>();
  private ScopeBuilder builder;
  private Set<String> builtins = Set.of();

  private ScopeScript() {
    commands.put(UNIT, w -> builder = unit(w));
    commands.put("open", w -> builder.open(kind(w[1]), at(w[2])));
    commands.put("close", w -> builder.close());
    commands.put("mark-open", w -> builder.markOpen(Integer.parseInt(w[1])));
    commands.put("builtins", w -> builtins = Set.of(w[1].split(",")));
    commands.put(
        "declare",
        w -> builder.declare(
            w[1],
            BindingKind.valueOf(w[2].toUpperCase(Locale.ROOT)),
            at(w[3]),
            flags(w[4])
        )
    );
    commands.put(
        "import",
        w -> builder.declareImport(
            w[1],
            at(w[2]),
            new ImportOrigin(w[3], NONE.equals(w[4]) ? "" : w[4], at(w[2])),
            flags(w[5])
        )
    );
    commands.put(
        "reference",
        w -> builder.reference(
            w[1],
            at(w[2]),
            ReferenceAccess.valueOf(w[3].toUpperCase(Locale.ROOT))
        )
    );
  }

  static String run(final List<String> lines) {
    final ScopeScript script = new ScopeScript();
    for (final String line : lines) {
      final String[] words = line.split(" ");
      script.commands.get(words[0]).accept(words);
    }
    final UnitScopes built = script.builder.build();
    return ScopeDump.of(script.builtins.isEmpty() ? built : built.withBuiltins(script.builtins));
  }

  private static ScopeBuilder unit(final String... w) {
    final ClassScopes classes = ClassScopes.valueOf(w[3].toUpperCase(Locale.ROOT));
    return new ScopeBuilder(
        new Span(1, 1, Integer.parseInt(w[1]), 1, 0, Integer.parseInt(w[2])),
        classes
    );
  }

  private static ScopeKind kind(final String word) {
    return ScopeKind.valueOf(word.toUpperCase(Locale.ROOT));
  }

  private static Span at(final String position) {
    final String[] parts = position.split(":");
    final int offset = Integer.parseInt(parts[parts.length - 1]);
    final int line = parts.length == 2 ? Integer.parseInt(parts[0]) : 1;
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

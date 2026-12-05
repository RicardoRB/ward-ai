package dev.ward.analysis.domain.rust;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.Span;
import dev.ward.analysis.domain.ir.SyntaxNode;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * Reports a named argument {@code name = value} of a formatting macro that the format string reads
 * by position, with {@code {}}, {@code {1}}, or a width or precision such as {@code {:1$}} or
 * {@code {:.*}}, instead of by its name. The macros are the print, format and write family of std.
 */
public final class RustNamedArgumentsCheck extends RustSyntaxCheck {
  private static final int SINGLE = 1;
  /** For each macro, where its format string is among the arguments. */
  private static final Map<String, Integer> FORMAT_AT =
      Map.of(
          "print",
          0,
          "println",
          0,
          "eprint",
          0,
          "eprintln",
          0,
          "format",
          0,
          "format_args",
          0,
          "panic",
          0,
          "write",
          1,
          "writeln",
          1
      );
  private static final Set<String> MACROS = Set.of("macroInvocation", "macroInvocationSemi");
  private static final Pattern UNICODE_ESCAPE = Pattern.compile("\\\\u\\{[0-9a-fA-F_]+}");
  private static final Pattern PLACEHOLDER = Pattern.compile("\\{\\{|}}|\\{([^{}]*)}");
  private static final Pattern POSITIONAL_REFERENCE = Pattern.compile("(\\d+)\\$");
  private static final Pattern INDEX = Pattern.compile("\\d+");
  private static final Pattern RAW = Pattern.compile("^r(#*)\"(.*)\"\\1$", Pattern.DOTALL);

  /** Creates the check with the message of each finding. */
  public RustNamedArgumentsCheck(final String message) {
    super(message);
  }

  @Override
  List<Span> spans(final SyntaxNode root, final SourceUnit unit) {
    return walk(root)
        .filter(node -> MACROS.contains(node.kind()))
        .flatMap(macro -> named(macro).stream())
        .toList();
  }

  private static List<Span> named(final SyntaxNode macro) {
    final Integer formatAt = FORMAT_AT.get(macroName(macro));
    final SyntaxNode holder = argumentsOf(macro);
    if (formatAt == null || holder == null) {
      return List.of();
    }
    final List<SyntaxNode> arguments =
        holder.children().stream()
            .filter(
                node ->
                    RustKinds.EXPRESSION.equals(node.kind())
                        || "macroNamedArgument".equals(node.kind())
            )
            .toList();
    if (arguments.size() <= formatAt) {
      return List.of();
    }
    final String format = formatString(arguments.get(formatAt));
    if (format == null) {
      return List.of();
    }
    final Set<Integer> positional = positionalReads(format);
    final List<Span> found = new ArrayList<>();
    for (int index = formatAt + 1; index < arguments.size(); index++) {
      final SyntaxNode argument = arguments.get(index);
      if ("macroNamedArgument".equals(argument.kind()) && positional.contains(
          index - formatAt - 1
      )) {
        found.add(argument.span());
      }
    }
    return found;
  }

  private static String macroName(final SyntaxNode macro) {
    final SyntaxNode path = RustTrees.child(macro, "simplePath");
    return path == null ? "" : RustTrees.text(path);
  }

  /** The node whose children are the arguments: the macro itself or its delimited tokens. */
  private static SyntaxNode argumentsOf(final SyntaxNode macro) {
    final SyntaxNode delimited = RustTrees.child(macro, "delimTokenTree");
    return delimited == null ? macro : delimited;
  }

  /** The text of the format string, or null when the argument is not a string literal. */
  private static String formatString(final SyntaxNode argument) {
    final List<SyntaxNode> leaves = RustLeaves.of(argument).toList();
    if (leaves.size() != SINGLE) {
      return null;
    }
    final String text = leaves.get(0).fields().getOrDefault("text", "");
    final Matcher raw = RAW.matcher(text);
    if (raw.matches()) {
      return raw.group(2);
    }
    if (text.length() >= 2 && text.startsWith("\"") && text.endsWith("\"")) {
      return UNICODE_ESCAPE.matcher(text.substring(1, text.length() - 1)).replaceAll("");
    }
    return null;
  }

  /** The argument positions that the placeholders of {@code format} read by number. */
  private static Set<Integer> positionalReads(final String format) {
    final Set<Integer> reads = new HashSet<>();
    int next = 0;
    final Matcher matcher = PLACEHOLDER.matcher(format);
    while (matcher.find()) {
      final String spec = matcher.group(1);
      if (spec == null) {
        continue;
      }
      final int colon = spec.indexOf(':');
      final String argument = (colon < 0 ? spec : spec.substring(0, colon)).strip();
      final String options = colon < 0 ? "" : spec.substring(colon + 1);
      final Matcher references = POSITIONAL_REFERENCE.matcher(options);
      while (references.find()) {
        reads.add(Integer.parseInt(references.group(1)));
      }
      if (options.contains(".*")) {
        reads.add(next++);
      }
      if (argument.isEmpty()) {
        reads.add(next++);
      } else if (INDEX.matcher(argument).matches()) {
        reads.add(Integer.parseInt(argument));
      }
    }
    return reads;
  }
}

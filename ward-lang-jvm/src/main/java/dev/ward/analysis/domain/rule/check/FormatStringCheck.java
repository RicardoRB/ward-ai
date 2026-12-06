package dev.ward.analysis.domain.rule.check;

import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.domain.rule.FactNeed;
import dev.ward.analysis.domain.rule.RuleMatch;
import dev.ward.analysis.domain.types.CallTarget;
import dev.ward.analysis.domain.types.ConstantValue;
import dev.ward.analysis.domain.types.FactKind;
import dev.ward.analysis.domain.types.TypeRef;
import dev.ward.analysis.domain.types.UnitTypeFacts;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.Optional;
import java.util.Set;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * Reports a call of a formatting method whose format string is a literal that does not fit the
 * arguments: an unknown conversion, too few or too many arguments, or an argument of a type the
 * conversion rejects, as Error Prone's FormatString and FloggerFormatString do. The methods are
 * named by their declaring type and name. A call whose target is unknown, whose format is not a
 * literal, or whose only argument is an array is never reported.
 */
public final class FormatStringCheck extends FactsCheck {
  private static final Pattern LITERAL = Pattern.compile("^\"((?:[^\"\\\\]|\\\\.)*+)\"$");
  private static final String EXPRESSION = "expression";
  private static final String LOCALE = "java.util.Locale";
  private static final FactNeed NEED =
      new FactNeed(Set.of(EXPRESSION), Set.of(FactKind.CALL, FactKind.TYPE, FactKind.CONSTANT));

  private final Set<String> declaringTypes;
  private final Set<String> names;
  private final String message;

  /**
   * Creates the check.
   *
   * @param declaringTypes qualified names of the types that declare the formatting methods
   * @param names names of the formatting methods
   * @param message the message reported at the call; {@code {value}} is the fault
   */
  public FormatStringCheck(
      final Set<String> declaringTypes,
      final Set<String> names,
      final String message
  ) {
    super(NEED);
    this.declaringTypes = Set.copyOf(declaringTypes);
    this.names = Set.copyOf(names);
    this.message = Objects.requireNonNull(message, "message");
  }

  @Override
  List<RuleMatch> check(final SyntaxNode root, final UnitTypeFacts types) {
    final Map<String, String> fields = FormatConstants.of(root);
    return SyntaxWalk.visits(root, Set.of(EXPRESSION)).stream()
        .map(SyntaxWalk.Visit::node)
        .flatMap(call -> reportOf(call, types, fields).stream())
        .toList();
  }

  private Optional<RuleMatch> reportOf(
      final SyntaxNode call,
      final UnitTypeFacts types,
      final Map<String,
      String> fields
  ) {
    final Optional<CallTarget> target = types.callTarget(call.span());
    if (target.isEmpty()
        || !declaringTypes.contains(target.get().declaringType().name())
        || !names.contains(target.get().name())) {
      return Optional.empty();
    }
    final List<SyntaxNode> arguments = CallArgumentNodes.all(call);
    final Optional<Format> format = formatOf(arguments, types, fields);
    if (format.isEmpty()) {
      return Optional.empty();
    }
    final List<SyntaxNode> values = arguments.subList(format.get().index() + 1, arguments.size());
    final List<Optional<TypeRef>> valueTypes =
        values.stream().map(value -> types.typeOf(value.span())).toList();
    if (valueTypes.size() == 1
        && valueTypes.get(0).filter(type -> type.arrayDepth() > 0).isPresent()) {
      return Optional.empty();
    }
    return FormatSpecifiers.fault(format.get().text(), valueTypes)
        .map(fault -> CheckSupport.at(call.span(), CheckSupport.fill(message, fault, "")));
  }

  /**
   * The format is the first argument, or the second one after a {@code Locale}, when its value is
   * known: a literal, a constant the type facts give, or a final field of the file that holds
   * literals. A first argument that is none of these nor a {@code Locale} is an expression whose
   * value this check does not know, so no later literal is taken for the format.
   */
  private static Optional<Format> formatOf(
      final List<SyntaxNode> arguments,
      final UnitTypeFacts types,
      final Map<String,
      String> fields
  ) {
    if (arguments.isEmpty()) {
      return Optional.empty();
    }
    final Optional<String> first = valueOf(arguments.get(0), types, fields);
    if (first.isPresent()) {
      return first.map(text -> new Format(0, text));
    }
    final boolean localeFirst =
        types.typeOf(arguments.get(0).span()).filter(
            type -> LOCALE.equals(type.name())
        ).isPresent();
    if (!localeFirst || arguments.size() < 2) {
      return Optional.empty();
    }
    return valueOf(arguments.get(1), types, fields).map(text -> new Format(1, text));
  }

  private static Optional<String> valueOf(
      final SyntaxNode argument,
      final UnitTypeFacts types,
      final Map<String,
      String> fields
  ) {
    final String source = SyntaxWalk.text(argument);
    final Matcher literal = LITERAL.matcher(source);
    if (literal.matches()) {
      return Optional.of(literal.group(1));
    }
    final Optional<String> constant =
        types.constant(argument.span()).map(ConstantValue::value).filter(String.class::isInstance)
            .map(String.class::cast);
    return constant.isPresent() ? constant : Optional.ofNullable(fields.get(source));
  }

  private record Format(int index, String text) {}
}

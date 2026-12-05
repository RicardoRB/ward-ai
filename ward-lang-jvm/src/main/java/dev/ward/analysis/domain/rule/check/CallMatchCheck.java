package dev.ward.analysis.domain.rule.check;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.domain.rule.FactNeed;
import dev.ward.analysis.domain.rule.FlowView;
import dev.ward.analysis.domain.rule.RuleMatch;
import dev.ward.analysis.domain.rule.ScopeView;
import dev.ward.analysis.domain.types.CallTarget;
import dev.ward.analysis.domain.types.FactKind;
import dev.ward.analysis.domain.types.TypeRef;
import dev.ward.analysis.domain.types.UnitTypeFacts;
import java.util.ArrayList;
import java.util.List;
import java.util.Objects;
import java.util.Optional;
import java.util.Set;
import java.util.regex.Pattern;

/**
 * Reports each call whose resolved target meets every given criterion: the declaring type, the
 * method name, the type of the receiver, and a pattern over the compact text of the call. A call
 * whose facts are unknown is never reported.
 */
public final class CallMatchCheck implements RuleCheck {
  private static final String EXPRESSION = "expression";
  private static final String STATEMENT = "statement";
  private static final String SEMICOLON = "';'";
  private static final int STATEMENT_PARTS = 2;
  private static final FactNeed NEED =
      new FactNeed(Set.of(EXPRESSION), Set.of(FactKind.CALL, FactKind.TYPE));

  private final Criteria criteria;
  private final CallMatchContext context;
  private final String message;

  /**
   * What a call must meet; an empty set or pattern places no limit.
   *
   * @param declaringTypes qualified names of the type that declares the called method
   * @param names names of the called method, or {@code type#name} for a method of one type
   * @param receiverTypes qualified names of the receiver's type
   * @param receiverArray whether the receiver must be an array
   * @param text a pattern found in the compact text of the call, empty for any text
   * @param spacedText a pattern found in the text of the call when its tokens are joined by one
   *     space, so that it can tell {@code new Thing(} from a method named {@code newThing(}
   * @param ignored whether the call must be a statement, so that its result is dropped
   * @param argumentTypes qualified names of the type of the first argument
   * @param anyArgumentTypes qualified names of the type of at least one argument
   * @param argumentPrimitiveArray whether at least one argument must be an array of primitives
   */
  public record Criteria(
      Set<String> declaringTypes,
      Set<String> names,
      Set<String> receiverTypes,
      boolean receiverArray,
      Pattern text,
      Pattern spacedText,
      boolean ignored,
      Set<String> argumentTypes,
      Set<String> anyArgumentTypes,
      boolean argumentPrimitiveArray
  ) {
    /** Copies the sets. */
    public Criteria {
      declaringTypes = Set.copyOf(declaringTypes);
      names = Set.copyOf(names);
      receiverTypes = Set.copyOf(receiverTypes);
      argumentTypes = Set.copyOf(argumentTypes);
      anyArgumentTypes = Set.copyOf(anyArgumentTypes);
      Objects.requireNonNull(text, "text");
      Objects.requireNonNull(spacedText, "spacedText");
    }
  }

  /**
   * Creates the check.
   *
   * @param criteria what a reported call meets
   * @param message the message reported at the call
   */
  public CallMatchCheck(final Criteria criteria, final String message) {
    this(criteria, CallMatchContext.ANYWHERE, message);
  }

  /**
   * Creates the check for calls in a given place.
   *
   * @param criteria what a reported call meets
   * @param context where a reported call sits
   * @param message the message reported at the call
   */
  public CallMatchCheck(
      final Criteria criteria,
      final CallMatchContext context,
      final String message
  ) {
    this.criteria = Objects.requireNonNull(criteria, "criteria");
    this.context = Objects.requireNonNull(context, "context");
    this.message = Objects.requireNonNull(message, "message");
  }

  @Override
  public FactNeed needs() {
    return NEED;
  }

  @Override
  public List<RuleMatch> matches(final SyntaxNode root) {
    return List.of();
  }

  @Override
  public List<RuleMatch> matches(
      final SyntaxNode root,
      final FlowView flow,
      final ScopeView scopes,
      final UnitTypeFacts types,
      final SourceUnit unit
  ) {
    final List<RuleMatch> matches = new ArrayList<>();
    for (final SyntaxWalk.Visit visit : SyntaxWalk.visits(root, Set.of(EXPRESSION))) {
      final SyntaxNode call = visit.node();
      if (meets(call, visit, types)) {
        matches.add(CheckSupport.at(call.span(), message));
      }
    }
    return List.copyOf(matches);
  }

  private boolean meets(
      final SyntaxNode call,
      final SyntaxWalk.Visit visit,
      final UnitTypeFacts types
  ) {
    final Optional<CallTarget> target = types.callTarget(call.span());
    return target.isPresent()
        && context.admits(visit.ancestors())
        && declares(target.get())
        && receiverMeets(call, types)
        && argumentMeets(call, types)
        && anyArgumentsMeet(call, types)
        && criteria.text().matcher(SyntaxWalk.text(call)).find()
        && criteria.spacedText().matcher(SyntaxWalk.spacedText(call)).find()
        && (!criteria.ignored() || isDroppedResult(call, visit, target.get()));
  }

  private boolean declares(final CallTarget target) {
    return (criteria.declaringTypes().isEmpty()
        || criteria.declaringTypes().contains(target.declaringType().name()))
        && (criteria.names().isEmpty()
            || criteria.names().contains(target.name())
            || criteria.names().contains(target.declaringType().name() + "#" + target.name()));
  }

  private boolean receiverMeets(final SyntaxNode call, final UnitTypeFacts types) {
    if (criteria.receiverTypes().isEmpty() && !criteria.receiverArray()) {
      return true;
    }
    final List<SyntaxNode> parts = call.children();
    if (parts.isEmpty() || !EXPRESSION.equals(parts.get(0).kind())) {
      return false;
    }
    final Optional<TypeRef> receiver = types.typeOf(parts.get(0).span());
    return receiver.isPresent()
        && (!criteria.receiverArray() || receiver.get().arrayDepth() > 0)
        && (criteria.receiverTypes().isEmpty()
            || criteria.receiverTypes().contains(receiver.get().name()));
  }

  private boolean argumentMeets(final SyntaxNode call, final UnitTypeFacts types) {
    return criteria.argumentTypes().isEmpty()
        || CallArgumentNodes.first(call)
            .flatMap(argument -> types.typeOf(argument.span()))
            .filter(type -> criteria.argumentTypes().contains(type.name()))
            .isPresent();
  }

  /** Tells whether the call is a whole expression statement, as in {@code call();}. */
  /** Whether the call is a whole statement whose result, which is not {@code void}, is dropped. */
  private static boolean isDroppedResult(
      final SyntaxNode call,
      final SyntaxWalk.Visit visit,
      final CallTarget target
  ) {
    final List<SyntaxNode> up = visit.ancestors();
    if (up.isEmpty() || target.returnsVoid()) {
      return false;
    }
    final SyntaxNode parent = up.get(up.size() - 1);
    final List<SyntaxNode> parts = parent.children();
    return STATEMENT.equals(parent.kind())
        && parts.size() == STATEMENT_PARTS
        && parts.get(0).span().equals(call.span())
        && SEMICOLON.equals(parts.get(1).kind())
        && !SwitchRuleValue.yields(up.subList(0, up.size() - 1));
  }

  /**
   * Tells whether some argument has one of the {@code any-argument-types}, or a primitive array.
   */
  private boolean anyArgumentsMeet(final SyntaxNode call, final UnitTypeFacts types) {
    return criteria.anyArgumentTypes().isEmpty() && !criteria.argumentPrimitiveArray()
        || CallArgumentNodes.all(call).stream()
            .map(argument -> types.typeOf(argument.span()))
            .flatMap(Optional::stream)
            .anyMatch(this::anyTypeMeets);
  }

  private boolean anyTypeMeets(final TypeRef type) {
    final boolean array = type.arrayDepth() > 0;
    final boolean typeOk =
        criteria.anyArgumentTypes().isEmpty()
            || !array && criteria.anyArgumentTypes().contains(type.name());
    final boolean arrayOk = !criteria.argumentPrimitiveArray() || array && type.primitive();
    return typeOk && arrayOk;
  }
}

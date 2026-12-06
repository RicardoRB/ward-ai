package dev.ward.analysis.domain.rule.check;

import dev.ward.analysis.domain.ir.SourceUnit;
import dev.ward.analysis.domain.ir.SyntaxNode;
import dev.ward.analysis.domain.port.AnalysisFailedException;
import dev.ward.analysis.domain.rule.FlowView;
import dev.ward.analysis.domain.rule.RuleMatch;
import dev.ward.analysis.domain.rule.ScopeView;
import dev.ward.analysis.domain.scope.Binding;
import dev.ward.analysis.domain.scope.BindingFlag;
import dev.ward.analysis.domain.scope.BindingKind;
import dev.ward.analysis.domain.scope.ReferenceAccess;
import dev.ward.analysis.domain.scope.ScopeKind;
import dev.ward.analysis.domain.scope.UnitScopes;
import java.util.Comparator;
import java.util.List;
import java.util.Set;
import java.util.stream.Stream;

/**
 * Reports each function or arrow parameter that nothing reads and that no later parameter reads
 * either (after-used, so {@code (key, value) => value} is accepted), except the parameters of an overload
 * signature, which have no body to read them. A name that starts with {@code _} is
 * left alone. A destructured parameter is reported only when {@code ignoreRestSiblings} is false,
 * since the rule cannot yet tell which destructured names sit next to a rest element. shortcut:
 * with ignoreRestSiblings true every destructured parameter is skipped, not only the siblings of a
 * rest element; upgrade when the pattern's rest element is visible to the check
 */
public final class BiomeUnusedParameterCheck implements RuleCheck {
  private static final Set<ScopeKind> FUNCTIONS = Set.of(ScopeKind.FUNCTION, ScopeKind.LAMBDA);
  private static final String IGNORED_PREFIX = "_";

  private final boolean ignoreRestSiblings;
  private final String message;

  /**
   * Creates the check.
   *
   * @param ignoreRestSiblings whether destructured parameters are skipped
   * @param message the message of each finding; {@code {value}} is the parameter's name
   */
  public BiomeUnusedParameterCheck(final boolean ignoreRestSiblings, final String message) {
    this.ignoreRestSiblings = ignoreRestSiblings;
    this.message = message;
  }

  /**
   * Always fails: the check reads the scopes, which only {@link #matches(SyntaxNode, FlowView,
   * ScopeView, SourceUnit)} is given.
   *
   * @throws AnalysisFailedException always
   */
  @Override
  public List<RuleMatch> matches(final SyntaxNode root) {
    throw new AnalysisFailedException("the unused-parameter check needs the scopes");
  }

  @Override
  public List<RuleMatch> matches(
      final SyntaxNode root,
      final FlowView flow,
      final ScopeView view,
      final SourceUnit unit
  ) {
    final UnitScopes scopes = view.scopes();
    return scopes.scopes().stream()
        .filter(scope -> FUNCTIONS.contains(scope.kind()) && !scope.open())
        .flatMap(scope -> reported(scope.bindings(), scopes))
        .map(
            binding ->
                CheckSupport.at(
                    binding.declaration(),
                    CheckSupport.fill(message, binding.name(), "")
                )
        )
        .sorted(Comparator.comparingInt(match -> match.span().startOffset()))
        .toList();
  }

  /** After-used: a plain parameter followed by a used parameter is left alone. */
  private Stream<Binding> reported(final List<Binding> bindings, final UnitScopes scopes) {
    final List<Binding> parameters =
        bindings.stream().filter(binding -> binding.kind() == BindingKind.PARAMETER).toList();
    final int lastUsed =
        parameters.stream()
            .filter(binding -> read(binding, scopes))
            .mapToInt(binding -> binding.declaration().startOffset())
            .max()
            .orElse(-1);
    return parameters.stream()
        .filter(binding -> unused(binding, scopes))
        .filter(
            binding ->
                binding.has(BindingFlag.DESTRUCTURED)
                    || binding.declaration().startOffset() > lastUsed
        );
  }

  private boolean read(final Binding binding, final UnitScopes scopes) {
    return scopes.usesOf(binding).stream().anyMatch(use -> use.access() != ReferenceAccess.WRITE);
  }

  private boolean unused(final Binding binding, final UnitScopes scopes) {
    return binding.kind() == BindingKind.PARAMETER
        && !binding.has(BindingFlag.TYPE_ONLY)
        && !binding.has(BindingFlag.PARAMETER_PROPERTY)
        && !binding.name().startsWith(IGNORED_PREFIX)
        && !(ignoreRestSiblings && binding.has(BindingFlag.DESTRUCTURED))
        && !read(binding, scopes);
  }
}

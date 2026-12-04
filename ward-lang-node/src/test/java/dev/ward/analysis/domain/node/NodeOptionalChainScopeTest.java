package dev.ward.analysis.domain.node;

import static org.assertj.core.api.Assertions.assertThat;

import dev.ward.analysis.domain.scope.Binding;
import dev.ward.analysis.domain.scope.BindingKind;
import dev.ward.analysis.domain.scope.ReferenceAccess;
import dev.ward.analysis.domain.scope.UnitScopes;
import java.util.List;
import org.junit.jupiter.api.Test;

/**
 * Checks the reads of an optional chain: the name right after {@code ?.} is a property, not a
 * variable, and the arguments and receivers around it are read as usual.
 */
class NodeOptionalChainScopeTest {
  private static List<String> readParameters(final UnitScopes scopes) {
    return scopes.scopes().stream()
        .flatMap(scope -> scope.bindings().stream())
        .filter(binding -> binding.kind() == BindingKind.PARAMETER)
        .filter(binding -> isRead(scopes, binding))
        .map(Binding::name)
        .toList();
  }

  private static boolean isRead(final UnitScopes scopes, final Binding binding) {
    return scopes.usesOf(binding).stream().anyMatch(use -> use.access() != ReferenceAccess.WRITE);
  }

  private static void assertReadParameters(final String source, final String... names) {
    for (final UnitScopes scopes :
        List.of(NodeScopeFixtures.typescript(source), NodeScopeFixtures.javascript(source))) {
      assertThat(readParameters(scopes)).as(source).containsExactlyInAnyOrder(names);
    }
  }

  @Test
  void theArgumentOfACallAfterAnOptionalMemberIsRead() {
    assertReadParameters("const f = (a, b, d) => a?.b.c(d);\n", "a", "d");
  }

  @Test
  void theArgumentOfAnOptionalCallIsRead() {
    assertReadParameters("const f = (a, d) => a?.(d);\n", "a", "d");
  }

  @Test
  void aBarePropertyAfterAnOptionalChainIsNoRead() {
    assertReadParameters("const f = (a, b) => a?.b;\n", "a");
  }

  @Test
  void aSecondOptionalChainKeepsItsPropertyAndReadsItsArgument() {
    assertReadParameters("const f = (a, b, c, e) => a?.b?.c(e);\n", "a", "e");
  }

  @Test
  void anOptionalPropertyNamedYieldInAConditionIsNoRead() {
    assertReadParameters("const f = (a, x, y) => a?.yield ? x : y;\n", "a", "x", "y");
  }

  @Test
  void aLongerMemberChainAfterAnOptionalChainReadsOnlyItsArgument() {
    assertReadParameters("const f = (a, b, c, e) => a?.b.c.d(e);\n", "a", "e");
  }

  @Test
  void anIndexAfterAnOptionalChainIsRead() {
    assertReadParameters("const f = (a, b, d) => a?.b[d];\n", "a", "d");
  }

  @Test
  void anOptionalIndexIsRead() {
    assertReadParameters("const f = (a, d) => a?.[d];\n", "a", "d");
  }

  @Test
  void aMemberOfACallResultAfterAnOptionalChainReadsTheArgument() {
    assertReadParameters("const f = (a, b, c, d) => a?.b(d).c;\n", "a", "d");
  }
}

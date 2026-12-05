package dev.ward.analysis.domain.rust;

import static org.assertj.core.api.Assertions.assertThat;

import dev.ward.analysis.domain.rule.RuleMatch;
import java.util.List;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.CsvSource;

class RustOutOfBoundsIndexingCheckTest {
  private static List<RuleMatch> found(final String source) {
    return new RustOutOfBoundsIndexingCheck("m").matches(RustScopeFixtures.tree(source));
  }

  @ParameterizedTest
  @CsvSource(
      delimiter = '#',
      value = {
          "let a = [1, 2, 3]; a[3];",
          "let a = [0u8; 4]; a[1_0];",
          "let a = [[0; 2]; 3]; a[3usize];",
          "let a: [u8; 2] = make(); a[2];",
          "let a = [1, 2, 3,]; let b = &a[2..4];",
          "let a = [1, 2, 3]; let b = &a[4..];",
          "let a = [1, 2, 3]; let b = &a[..=3];",
          "let a = [f(1, 2), g(3)]; a[2];"
      }
  )
  void anIndexOrRangeOutsideAnArrayWhoseLengthIsStatedIsReported(final String body) {
    assertThat(found("fn f() { " + body + " }")).hasSize(1);
  }

  @ParameterizedTest
  @CsvSource(
      delimiter = '#',
      value = {
          "let a = [1, 2, 3]; a[2]; a[1..3]; a[3..]; a[..=2]; a[..]; a[0..0];",
          "let a = vec![1, 2, 3]; a[5];",
          "let a = [1, 2, 3].to_vec(); a[5];",
          "let a = [1, 2, 3]; let a = [0; 9]; a[8]; ",
          "let a = [1, 2, 3]; let g = |a: Vec<u8>| a[5];",
          "let a = [1, 2, 3]; a[i];",
          "let a = [1, 2, 3]; a[1 + 5];",
          "let a = [\"x\", \"y\"]; a[2];",
          "let a = [1; N]; a[5];",
          "let a: [u8; N] = make(); a[5];",
          "let (a, b) = ([1], [2]); a[3];",
          "let a = [1, 2, 3]; fn g() { a[5]; }",
          "let a: [u8; 99999999999] = make(); a[5];"
      }
  )
  void anythingElseIsLeftAlone(final String body) {
    assertThat(found("fn f() { " + body + " }")).isEmpty();
  }

  @ParameterizedTest
  @CsvSource(
      delimiter = '#',
      value = {
          "fn f(a: [u8; 4]) { a[4]; }",
          "fn f(a: &[u8; 4]) { a[4]; }",
          "fn f(mut a: &mut [u8; 4]) { a[9]; }"
      }
  )
  void aParameterTypeStatesTheLength(final String source) {
    assertThat(found(source)).hasSize(1);
  }

  @ParameterizedTest
  @CsvSource(
      delimiter = '#',
      value = {
          "fn f(a: &[u8]) { a[4]; }",
          "fn f(a: [u8; 4], b: u8) { let a = 1; a[4]; }",
          "fn f(a: [u8; 4]) { a[3]; }"
      }
  )
  void aSliceAShadowedNameAndAnIndexInsideTheLengthAreNotReported(final String source) {
    assertThat(found(source)).isEmpty();
  }

  @Test
  void eachFunctionIsReadOnItsOwn() {
    final String source =
        "fn f() { let a = [1, 2]; a[2]; }\nfn g() { let a = [0; 9]; a[2]; }\nfn h() { a[2]; }";

    assertThat(found(source)).hasSize(1);
  }
}

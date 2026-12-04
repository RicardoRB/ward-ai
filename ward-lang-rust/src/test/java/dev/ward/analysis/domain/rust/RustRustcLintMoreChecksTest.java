package dev.ward.analysis.domain.rust;

import static org.assertj.core.api.Assertions.assertThat;

import dev.ward.analysis.domain.rule.RuleMatch;
import dev.ward.analysis.domain.rule.check.RuleCheck;
import java.util.List;
import org.junit.jupiter.api.Test;

class RustRustcLintMoreChecksTest {
  private static final int SECOND = 2;
  private static final int THIRD = 3;

  private static List<Integer> lines(final RuleCheck check, final String source) {
    final List<RuleMatch> found = check.matches(RustScopeFixtures.tree(source));
    return found.stream().map(match -> match.span().startLine()).toList();
  }

  @Test
  void aRepeatedReprHintIsReportedAtItsFirstMention() {
    final RuleCheck check = new RustRepeatedReprsCheck("m");

    assertThat(lines(check, "#[repr(C)]\n#[repr(C)]\nstruct S;\n")).containsExactly(1);
    assertThat(lines(check, "#[repr(C, C)]\nstruct S;\n")).containsExactly(1);
    assertThat(lines(check, "#[repr(C)]\n#[repr(packed)]\nstruct S;\n")).isEmpty();
  }

  @Test
  void unneededBracesAreReportedButABlockWithStatementsIsNot() {
    final RuleCheck check = new RustUnusedBracesCheck("m");

    assertThat(lines(check, "fn f(b: bool) {\n if { b } {}\n}\n")).containsExactly(SECOND);
    assertThat(lines(check, "fn f(b: bool) {\n if b {}\n g({ 1 });\n}\n")).containsExactly(THIRD);
    assertThat(lines(check, "fn f() {\n g({ let a = 1; a });\n}\n")).isEmpty();
    assertThat(lines(check, "fn f() {\n g({ a = 1 });\n}\n")).isEmpty();
  }

  @Test
  void anUnsafeBlockWithNothingRiskyIsReported() {
    final RuleCheck check = new RustUnusedUnsafeCheck("m");

    assertThat(lines(check, "fn f() -> i32 {\n unsafe { 1 + 1 }\n}\n")).containsExactly(SECOND);
    assertThat(lines(check, "fn f(p: *const i32) -> i32 {\n unsafe { *p }\n}\n")).isEmpty();
    assertThat(lines(check, "fn f() {\n unsafe { g() }\n}\n")).isEmpty();
    assertThat(lines(check, "fn f() {\n unsafe { STATIC_ITEM }\n}\n")).isEmpty();
  }

  @Test
  void aReferenceToAStaticMutIsReportedButARawAccessIsNot() {
    final RuleCheck check = new RustStaticMutRefsCheck("m");
    final String declared = "static mut C: i32 = 0;\n";

    assertThat(lines(check, declared + "fn f() {\n unsafe { &mut C };\n}\n")).containsExactly(
        THIRD
    );
    assertThat(lines(check, declared + "fn f() {\n unsafe { C += 1 };\n}\n")).isEmpty();
    assertThat(lines(check, declared + "fn f(C: i32) {\n let r = &C;\n}\n")).isEmpty();
    assertThat(
        lines(check, "static D: u8 = { let mut a = 1; a };\nfn f() {\n let r = &D;\n}\n")
    ).isEmpty();
    assertThat(lines(check, "static C: i32 = 0;\nfn f() {\n let r = &C;\n}\n")).isEmpty();
  }

  @Test
  void aNamedArgumentReadByPositionIsReported() {
    final RuleCheck check = new RustNamedArgumentsCheck("m");

    assertThat(lines(check, "fn f() {\n println!(\"{}\", a = 1);\n}\n")).containsExactly(SECOND);
    assertThat(lines(check, "fn f() {\n println!(\"{a}\", a = 1);\n}\n")).isEmpty();
    assertThat(lines(check, "fn f() {\n println!(\"{} {b}\", 1, b = 2);\n}\n")).isEmpty();
    assertThat(lines(check, "fn f() {\n println!(\"{{}}\", a = 1);\n}\n")).isEmpty();
    assertThat(lines(check, "fn f() {\n write!(w, \"{0}\", a = 1);\n}\n")).containsExactly(SECOND);
  }

  @Test
  void aDocCommentOnAStatementIsReportedButOnAnItemIsNot() {
    final RuleCheck check = new RustUnusedDocCommentsCheck("m");

    assertThat(docLines(check, "fn f() {\n /// d\n let a = 1;\n}\n")).containsExactly(SECOND);
    assertThat(docLines(check, "/// d\nfn f() {\n let a = 1;\n}\n")).isEmpty();
    assertThat(docLines(check, "fn f() {\n //// d\n let a = 1;\n}\n")).isEmpty();
    assertThat(docLines(check, "fn f() {\n /// d\n struct S;\n}\n")).isEmpty();
  }

  private static List<Integer> docLines(final RuleCheck check, final String source) {
    final List<RuleMatch> found =
        check.matches(RustScopeFixtures.tree(source), null, RustScopeFixtures.unit(source));
    return found.stream().map(match -> match.span().startLine()).toList();
  }
}

package dev.ward.analysis.domain.rust;

import static org.assertj.core.api.Assertions.assertThat;

import dev.ward.analysis.domain.types.FactKind;
import dev.ward.analysis.domain.types.UnitTypeFacts;
import dev.ward.analysis.frontend.antlr.AntlrLanguageFrontend;
import java.util.EnumSet;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;

class RustTypeFactsTest {
  private static final String USIZE = "usize";

  @Test
  void literalsLocalsAndParametersAreTypedFromWhatTheSourceStates() {
    final Map<String, String> types = RustTypeFixtures.types(
        "fn f(a: &mut [u8], n: i32) { let s: String = String::new(); let t = \"x\"; let c = 'c';"
            + " let b = true; let u = 1u8; let k = 2; a; n; s; t; c; b; u; k; }"
    );

    assertThat(types).containsEntry("a", "&mut [u8]").containsEntry("n", "i32")
        .containsEntry("s", "String").containsEntry("t", "&str").containsEntry("c", "char")
        .containsEntry("b", "bool").containsEntry("u", "u8").doesNotContainKey("k");
  }

  @Test
  void stdMethodsFollowTheReceiverAndTheStdTable() {
    final Map<String, String> types = RustTypeFixtures.types(
        "fn f(v: Vec<u8>, s: String, o: Option<&str>) { v.len(); s.as_str(); v.iter();"
            + " v.iter().next(); o.unwrap(); s.chars().count(); v.first(); s.clone();"
            + " v.to_vec(); v.get(0); }"
    );

    assertThat(types).containsEntry("v.len()", USIZE).containsEntry("s.as_str()", "&str")
        .containsEntry("v.iter()", "Iterator<&u8>")
        .containsEntry("v.iter().next()", "Option<&u8>")
        .containsEntry("o.unwrap()", "&str").containsEntry("s.chars().count()", USIZE)
        .containsEntry("v.first()", "Option<&u8>").containsEntry("s.clone()", "String")
        .containsEntry("v.to_vec()", "Vec<u8>").containsEntry("v.get(0)", "Option<&u8>");
  }

  @Test
  void fieldsMethodsAndSelfOfTheFilesOwnTypesAreResolved() {
    final Map<String, String> types = RustTypeFixtures.types(
        "struct S { items: Vec<String>, n: usize }\n"
            + "impl S { fn new() -> Self { S { items: Vec::new(), n: 0 } }\n"
            + "  fn count(&self) -> usize { self.items.len() }\n"
            + "  fn first(&self) -> Option<&String> { self.items.first() }\n"
            + "  fn run(&self) { self.items; self.n; self.count(); S::new(); self.first().unwrap(); } }"
    );

    assertThat(types).containsEntry("self.items", "Vec<String>").containsEntry("self.n", USIZE)
        .containsEntry("self.count()", USIZE).containsEntry("S::new()", "S")
        .containsEntry("self.first().unwrap()", "&String")
        .containsEntry("self.items.len()", USIZE);
  }

  @Test
  void aNameBoundByAPatternHidesTheOuterTypeAndShadowingFollowsTheScope() {
    final Map<String, String> types = RustTypeFixtures.types(
        "fn f(x: String) { let x = x.len(); x.pow(2); if let Some(y) = o { }"
            + " let y: Vec<u8> = Vec::new(); y.len(); }"
    );

    assertThat(types).containsEntry("x.pow(2)", USIZE).containsEntry("y.len()", USIZE);
    assertThat(
        RustTypeFixtures.types("fn f(x: String) { match z { Some(x) => x.len(), _ => 0 }; }")
    )
        .doesNotContainKey("x.len()");
  }

  @Test
  void whatTheSourceDoesNotStateIsAbsent() {
    final Map<String, String> types = RustTypeFixtures.types(
        "use other::Thing;\nfn f<T>(t: T, th: Thing, v: Vec<T>) { t; th; v.len(); t.foo(); th.bar();"
            + " v.iter().map(|x| x).count(); unknown_fn(); }"
    );

    assertThat(types).doesNotContainKeys("t", "t.foo()", "th.bar()", "unknown_fn()")
        .containsEntry("th", "other::Thing")
        .containsEntry("v.len()", USIZE).doesNotContainKey("v.iter().map(|x|x).count()");
  }

  @Test
  void aTraitMethodOfTheFileOrAnImportedNameStopsTheStdTable() {
    final Map<String, String> types = RustTypeFixtures.types(
        "trait Ext { fn len(&self) -> bool; }\nuse mine::Vec;\n"
            + "fn f(v: Vec<u8>, s: String) { v.len(); s.len(); s.is_empty(); }"
    );

    assertThat(types).doesNotContainKeys("v.len()", "s.len()").containsEntry(
        "s.is_empty()",
        "bool"
    );
  }

  @Test
  void iteratorsLoopsAndRangesGiveItemTypes() {
    final Map<String, String> types = RustTypeFixtures.types(
        "fn f(v: Vec<String>, n: usize) { for s in &v { s; } for t in v.iter() { t; }"
            + " for i in 0..n { i; } v.iter().cloned(); v.iter().enumerate(); }"
    );

    assertThat(types).containsEntry("s", "&String").containsEntry("t", "&String")
        .containsEntry("i", USIZE).containsEntry("v.iter().cloned()", "Iterator<String>")
        .containsEntry("v.iter().enumerate()", "Iterator<(usize, &String)>");
  }

  @Test
  void referencesTuplesAndOperatorsAreTyped() {
    final Map<String, String> types = RustTypeFixtures.types(
        "fn f(a: u32, b: u32, s: String, t: (i32, String)) { &a; a + b; a < b; s + \"x\"; t.0; t.1;"
            + " a as u8; vec![1u8]; format!(\"{}\", a); }"
    );

    assertThat(types).containsEntry("&a", "&u32").containsEntry("a+b", "u32")
        .containsEntry("a<b", "bool").containsEntry("s+\"x\"", "String")
        .containsEntry("t.0", "i32").containsEntry("t.1", "String").containsEntry("aasu8", "u8");
  }

  @Test
  void aStdAliasIsReadWithItsImplicitErrorType() {
    final Map<String, String> types = RustTypeFixtures.types(
        "use std::io;\nfn f() -> io::Result<String> { let r: io::Result<u8> = g(); r; r.unwrap(); r.ok(); }"
    );

    assertThat(types).containsEntry("r", "Result<u8, _>").containsEntry("r.unwrap()", "u8")
        .containsEntry("r.ok()", "Option<u8>");
  }

  @Test
  void aFileWithASyntaxErrorHasNoFacts() {
    final UnitTypeFacts facts = new RustTypeFacts(new AntlrLanguageFrontend()).factsOf(
        RustScopeFixtures.unit("fn f( { let a: u8 = 1; a }"),
        List.of(),
        EnumSet.of(FactKind.TYPE)
    );

    assertThat(facts).isSameAs(UnitTypeFacts.none());
  }
}

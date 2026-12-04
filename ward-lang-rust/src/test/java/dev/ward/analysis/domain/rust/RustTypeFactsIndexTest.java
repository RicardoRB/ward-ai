package dev.ward.analysis.domain.rust;

import static org.assertj.core.api.Assertions.assertThat;

import java.util.Map;
import org.junit.jupiter.api.Test;

class RustTypeFactsIndexTest {
  @Test
  void anIndexIsTheElementAndARangeIndexIsASlice() {
    final Map<String, String> types = RustTypeFixtures.types(
        "fn f(v: Vec<u8>, n: usize, s: String) { v[0]; v[n]; v[1..2]; s[0]; }"
    );

    assertThat(types).containsEntry("v[0]", "u8").containsEntry("v[n]", "u8")
        .containsEntry("v[1..2]", "[u8]").doesNotContainKey("s[0]");
  }

  @Test
  void aStdAliasIsReadWithItsImplicitErrorType() {
    final Map<String, String> types = RustTypeFixtures.types(
        "use std::io;\nfn f() -> io::Result<String> { let r: io::Result<u8> = g(); r; r.unwrap(); r.ok(); }"
    );

    assertThat(types).containsEntry("r", "Result<u8, _>").containsEntry("r.unwrap()", "u8")
        .containsEntry("r.ok()", "Option<u8>");
  }
}

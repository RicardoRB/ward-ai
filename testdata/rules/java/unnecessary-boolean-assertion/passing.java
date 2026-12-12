import static org.junit.jupiter.api.Assertions.assertTrue;

class FlagTest {
  void check(boolean ready) {
    assertTrue(ready);
  }
}

final class QuotedJavaUnnecessaryBooleanAssertion {
  // assertTrue(true);
  private String quoted = "assertTrue(true);";
}

import org.junit.jupiter.api.Test;

final class CounterTest {
  @Test
  public void testCounts() {
  }

  public void testOrder(int first) {
  }

  public int testValue() {
    return 1;
  }
}

/** The JUnit 3 runner runs these by their name. */
final class LedgerTest extends TestCase {
  public void testBalance() {
  }
}

final class QualifiedTest extends junit.framework.TestCase {
  public void testBalance() {
  }
}

final class InheritedTest extends LedgerTest {
  public void testTotals() {
  }
}

final class ConnectionTester {
  public void testConnection() {
  }
}

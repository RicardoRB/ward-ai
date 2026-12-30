import org.junit.jupiter.api.Test;

final class CounterTest {
  @Test
  void countsUp() {
  }

  void setUp() {
  }
}

final class MarkedTest {
  @Test
  void countsUp() {
  }

  @Deprecated
  void setUp() { // hit
  }
}

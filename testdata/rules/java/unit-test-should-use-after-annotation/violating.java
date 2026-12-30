import org.junit.jupiter.api.Test;

final class CounterTest {
  @Test
  void countsUp() {
  }

  void tearDown() {
  }
}

final class MarkedTest {
  @Test
  void countsUp() {
  }

  @Deprecated
  void tearDown() { // hit
  }
}

import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

final class CounterTest {
  @Test
  void countsUp() {
  }

  @BeforeEach
  void setUp() {
  }
}

final class MethodScoped {
  @org.testng.annotations.BeforeMethod
  void setUp() {}
}

final class ClassScoped {
  @org.junit.BeforeClass
  public static void setUp() {}
}

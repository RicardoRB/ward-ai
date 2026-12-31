import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.Test;

final class CounterTest {
  @Test
  void countsUp() {
  }

  @AfterEach
  void tearDown() {
  }
}

final class MethodScoped {
  @org.testng.annotations.AfterMethod
  void tearDown() {}
}

final class ClassScoped {
  @org.junit.AfterClass
  public static void tearDown() {}
}

import java.util.List;
import org.junit.jupiter.api.Test;

final class OrderTest {
  @Test
  void totals() {
    for (Order o : orders()) {
      if (o.paid()) {
        assertTrue(o.total() > 0);
      }
    }
  }

  @Test
  void waits() {
    while (busy()) {
      pause();
    }
    switch (mode()) {
      case 1:
        break;
      default:
        break;
    }
  }
}

class LambdaBranch {
  @Test
  public void f() {
    run(() -> {
      if (ready()) { // BAD
        go();
      }
    });
  }
}

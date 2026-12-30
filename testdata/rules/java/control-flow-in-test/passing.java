import org.junit.jupiter.api.Test;

final class OrderTest {
  @Test
  void totals() {
    assertTrue(orders().size() > 0);
  }

  private void helper() {
    for (Order o : orders()) {
      if (o.paid()) {
        assertTrue(o.total() > 0);
      }
    }
  }
}

final class AnonymousTest {
  @Test
  void runs() {
    Runnable task =
        new Runnable() {
          public void run() {
            if (orders().isEmpty()) {
              return;
            }
          }
        };
    assertNotNull(task);
  }
}

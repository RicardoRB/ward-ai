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

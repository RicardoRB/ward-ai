import org.junit.jupiter.api.Test;

final class RouterTest {
  @Test
  void callsOnly() {
    client.get().uri("/x").exchange();
  }
}

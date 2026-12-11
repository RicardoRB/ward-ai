import org.junit.jupiter.api.Test;

final class RouterTest {
  @Test
  void missingPage() {
    client.get().uri("/missing").exchange().expectStatus().isNotFound();
  }

  @Test
  void body() {
    client.get().uri("/x").exchange().expectBody().isEmpty();
  }
}

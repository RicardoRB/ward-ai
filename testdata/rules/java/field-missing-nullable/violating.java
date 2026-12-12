import org.jspecify.annotations.NullMarked;

@NullMarked
final class Session {
  private String token = null;
  private String user = "guest";

  void reset() {
    this.user = null;
  }
}

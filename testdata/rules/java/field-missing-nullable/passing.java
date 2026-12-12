import org.jspecify.annotations.NullMarked;
import org.jspecify.annotations.Nullable;

@NullMarked
final class Session {
  private @Nullable String token = null;
  private String user = "guest";
  private int count = 0;

  void reset() {
    String user = null;
    count = 0;
  }

  // private String note = null; is only a comment
  String text = "private String note = null;";
}

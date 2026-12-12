import java.util.List;
import org.jspecify.annotations.Nullable;

final class Lookup {
  @Nullable List<String> names() {
    return null;
  }

  List<String> empty() {
    return List.of();
  }

  String name() {
    return null;
  }

  // List<String> names() { return null; } is only a comment
  String text = "return null;";
}

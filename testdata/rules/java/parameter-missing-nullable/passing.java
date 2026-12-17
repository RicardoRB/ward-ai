import org.jspecify.annotations.NullMarked;
import org.jspecify.annotations.Nullable;

@NullMarked
final class Names {
  String show(@Nullable String name) {
    if (name == null) {
      return "none";
    }
    return name;
  }

  String check(String name) {
    if (name == null) {
      throw new IllegalArgumentException("name");
    }
    return name;
  }

  String reassigned(String name) {
    name = normalize(name);
    if (name == null) {
      return "none";
    }
    return name;
  }

  int steps(Node node) {
    int count = 0;
    while (node != null) {
      count++;
      node = node.parent();
    }
    return count;
  }

  int cursor(Node start) {
    int count = 0;
    for (; start != null; start = start.next()) {
      count++;
    }
    return count;
  }

  String normalize(String name) {
    return name;
  }

  boolean positive(int value) {
    return value != 0;
  }

  // if (name == null) is only a comment
  String text = "if (name == null)";
}

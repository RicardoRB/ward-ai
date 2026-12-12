import org.jspecify.annotations.NullMarked;

@NullMarked
final class Names {
  String show(String name) {
    if (name == null) {
      return "none";
    }
    return name;
  }
}

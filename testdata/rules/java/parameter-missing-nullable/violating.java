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

@NullMarked
final class Walker {
  int steps(Node node, Node other) {
    int count = 0;
    while (node != null) {
      count++;
      other = other.next();
    }
    return count;
  }
}

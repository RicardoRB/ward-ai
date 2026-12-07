// passes
final class Check {
  boolean test(java.util.List<String> names, String id) {
    return names.contains(id);
  }
}

final class Remover {
  void drop(java.util.List<Long> ids) {
    ids.remove(0);
  }
}

import java.util.List; import java.util.Map; final class T {
  boolean run(List<String> names, Map<String, Long> ids) {
    return names.contains(1) || ids.containsKey(2L);
  }
}

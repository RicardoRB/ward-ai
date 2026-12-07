final class Sizes {
  boolean never(StringBuilder text) {
    return 0 > text.length();
  }

  boolean always(java.util.Map<String, String> map, boolean flag) {
    return (map.size() >= 0) && flag;
  }

  boolean mirrored(java.util.List<String> items) {
    return 0 <= items.size();
  }
}

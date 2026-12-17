final class Sample {
  int sum(java.util.Map<String, Integer> map) {
    int total = 0;
    for (java.util.Map.Entry<String, Integer> e : map.entrySet()) {
      total += e.getValue();
    }
    return total;
  }
}

final class QuotedJavaWmiWrongMapIterator {
  // for (String key : map.keySet()) {
  private String quoted = "for (String key : map.keySet()) {";
}

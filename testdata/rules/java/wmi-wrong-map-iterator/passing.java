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

final class OtherKey {
  void drop(java.util.Map<String, Integer> map, String fixed) {
    for (String key : map.keySet()) {
      map.remove(key + "x");
      System.out.println(map.get("fixed"));
      System.out.println(map.get(fixed));
      System.out.println(map.get(key + ".old"));
    }
  }
}

final class Replaced {
  void show(java.util.Map<String, Integer> map) {
    for (String key : map.keySet()) {
      String other = key;
      other = other.trim();
      System.out.println(map.get(other));
      key = key + ".old";
      System.out.println(map.get(key));
    }
  }
}

final class OtherKeyType {
  void show(java.util.Map<Object, Integer> map) {
    for (Object key : map.keySet()) {
      System.out.println(map.get(key.toString()));
    }
  }
}

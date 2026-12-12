import com.google.common.collect.Multimap;

class Counts {
  int size(Multimap<String, String> map) {
    return map.keySet().size();
  }

  int count(Multimap<String, String> map, String key) {
    return map.keys().count(key);
  }

  void loop(Multimap<String, String> map) {
    for (String key : map.keySet()) {
      System.out.println(key);
    }
  }
}

final class QuotedKeys {
  // map.keys().size()
  private String quoted = "map.keys().size()";
}

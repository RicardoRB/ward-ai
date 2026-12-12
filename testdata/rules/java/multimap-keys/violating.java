import com.google.common.collect.Multimap;

class Counts {
  int size(Multimap<String, String> map) {
    return map.keys().size();
  }

  void loop(Multimap<String, String> map) {
    for (String key : map.keys()) {
      System.out.println(key);
    }
  }

  Object stream(Multimap<String, String> map) {
    return map.keys().stream().count();
  }
}

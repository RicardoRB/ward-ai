final class Sample {
  int sum(java.util.Map<String, Integer> map) {
    int total = 0;
    for (String key : map.keySet()) {
      total += map.get(key);
    }
    return total;
  }
}

final class Also {
  void show(java.util.Map<String, Integer> map) {
    for (var key : map.keySet()) {
      System.out.println(key + map.get(key));
    }
  }
}

final class Cast {
  void show(java.util.Map<String, Integer> map) {
    for (Object key : map.keySet()) {
      System.out.println(map.get((String) key));
    }
  }
}

final class CastLocal {
  void show(java.util.Map<String, Integer> params) {
    for (Object o : params.keySet()) {
      String name = (String) o;
      System.out.println(params.get(name));
    }
  }
}

final class Copied {
  void show(java.util.Map<String, Integer> map) {
    for (String key : map.keySet()) {
      String same = key;
      System.out.println(map.get(same));
    }
  }
}

final class Converted {
  void show(java.util.Map<String, Integer> map) {
    for (String key : map.keySet()) {
      System.out.println(map.get(key.toString()));
    }
  }
}

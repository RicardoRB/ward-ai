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

import com.google.common.cache.CacheLoader;

final class Loaders {
  static final CacheLoader<String, String> NAMED =
      new CacheLoader<String, String>() {
        @Override
        public String load(String key) {
          return key;
        }
      };

  static String lookup(String key) {
    return null;
  }

  // public String load(String key) { return null; } is only a comment
  String text = "public String load(String key) { return null; }";
}

final class Plain {
  public String load(String key) {
    return null;
  }
}

import com.google.common.cache.CacheLoader;

final class Loaders {
  static final CacheLoader<String, String> NAMED =
      new CacheLoader<String, String>() {
        @Override
        public String load(String key) {
          return null;
        }
      };
}

final class Missing extends CacheLoader<String, String> {
  @Override
  public String load(String key) {
    if (key.isEmpty()) {
      return null;
    }
    return key;
  }
}

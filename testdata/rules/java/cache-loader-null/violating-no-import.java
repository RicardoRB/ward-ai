final class Missing extends CacheLoader<String, String> {
  public String load(String key) {
    return null;
  }
}

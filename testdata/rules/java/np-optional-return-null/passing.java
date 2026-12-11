final class Check {
  Optional<String> find(String key) {
    return Optional.empty();
  }
}

final class Mapped {
  Optional<String> find(String key) {
    return Optional.of(key).map(k -> {
      if (k.isEmpty()) {
        return null;
      }
      return k.trim();
    });
  }

  Optional<String> viaAnonymous(String key) {
    Function<String, String> f = new Function<String, String>() {
      public String apply(String k) {
        return null;
      }
    };
    return Optional.of(key).map(f);
  }
}

final class QuotedJavaNpOptionalReturnNull {
  // return null;
  private String quoted = "return null;";
}

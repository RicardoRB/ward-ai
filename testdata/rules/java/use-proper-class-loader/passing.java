class Loaders {
  ClassLoader loader() {
    return Thread.currentThread().getContextClassLoader();
  }
}

final class QuotedJavaUseProperClassLoader {
  // return Widget.class.getClassLoader();
  private String quoted = "return Widget.class.getClassLoader();";
}

final class OtherLoaders {
  ClassLoader fromLoader(org.example.ResourceLoader resourceLoader) {
    return resourceLoader.getClassLoader();
  }
}

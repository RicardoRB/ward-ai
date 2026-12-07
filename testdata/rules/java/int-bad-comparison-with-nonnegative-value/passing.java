@interface Res {
  long size() default -1;
}

final class Sizes {
  boolean empty(java.util.List<String> values) {
    return values.size() > 0 || values.size() >= 1;
  }

  Long first(Res res) {
    return res.size() < 0 ? null : res.size();
  }
}

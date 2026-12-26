final class Sample {
  void run(Object lock, java.util.List<String> list, int n) throws Exception {
    Integer a = 1;
    Object o = Integer.valueOf(a.intValue());
  }
}

final class Flags {
  private Boolean flag = true;

  Object again(java.lang.Long size) {
    Object kept = Long.valueOf(size.longValue());
    return Boolean.valueOf(this.flag.booleanValue());
  }
}

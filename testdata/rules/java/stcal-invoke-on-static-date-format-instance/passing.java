
class Sample {
  java.text.DateFormat fmt;
  private static final ThreadLocal<java.text.SimpleDateFormat> PER_THREAD =
      ThreadLocal.withInitial(() -> new java.text.SimpleDateFormat("yyyy"));

  String run(java.util.Date d) {
    return fmt.format(d);
  }

  String perThread(java.util.Date d) {
    return PER_THREAD.get().format(d);
  }

  String behindLocal(java.util.Date d) {
    java.text.SimpleDateFormat own = PER_THREAD.get();
    return own.format(d);
  }
}

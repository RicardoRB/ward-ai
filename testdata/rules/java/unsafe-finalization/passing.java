class Sample {
  private long handle;

  private static native void play(long handle);

  void run() {
    try {
      play(handle);
    } finally {
      java.lang.ref.Reference.reachabilityFence(this);
    }
  }

  @Override
  protected void finalize() {}
}

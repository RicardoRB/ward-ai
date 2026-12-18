class Sample {
  private long handle;

  private static native void play(long handle);

  void run() {
    play(handle);
  }

  @Override
  protected void finalize() {}
}

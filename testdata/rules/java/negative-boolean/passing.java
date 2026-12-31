class Passing {
  private boolean ready;
  private boolean notion;
  private int notCount;
  boolean found() { return true; }
  void notifyAll(boolean notify) {}

  // private boolean isNotReady;
  String note = "private boolean isNotReady;";
}

class Overrides implements Flags {
  @Override
  public boolean isNotEmpty() {
    return true;
  }
}

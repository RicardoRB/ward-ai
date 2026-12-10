class Point {
  public int x;
  public int y;
  public int z;

  public int getX() {
    return x;
  }

  public void setX(int value) {
    x = value;
  }
}

class RecordingBase {
  private final java.util.List<String> sent = new java.util.ArrayList<>();
  private final java.util.List<String> failed = new java.util.ArrayList<>();
  private String lastTarget;
  private int attempts;
  private Runnable clock;
  private Object gateway;

  java.util.List<String> getSent() {
    return sent;
  }

  java.util.List<String> getFailed() {
    return failed;
  }

  String getLastTarget() {
    return lastTarget;
  }

  void setAttempts(int value) {
    attempts = value;
  }

  int getAttempts() {
    return attempts;
  }

  Object buildService() {
    clock = () -> sent.add("tick");
    gateway = (Runnable) () -> failed.add("none");
    return gateway;
  }

  String run(String target) {
    lastTarget = target;
    if (target.isEmpty()) {
      return "";
    }
    clock.run();
    return target;
  }
}

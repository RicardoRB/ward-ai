class Flag implements Runnable {
  private volatile boolean done;

  public void run() {
    done = true;
  }

  public boolean isDone() {
    return done;
  }
}

class Plain {
  private boolean done;

  void stop() {
    done = true;
  }

  boolean isDone() {
    return done;
  }
}

class Latch implements Runnable {
  private final java.util.concurrent.locks.ReentrantLock guard =
      new java.util.concurrent.locks.ReentrantLock();
  private boolean done;

  public void run() {
    guard.lock();
    try {
      done = true;
    } finally {
      guard.unlock();
    }
  }

  public boolean isDone() {
    guard.lock();
    try {
      return done;
    } finally {
      guard.unlock();
    }
  }
}

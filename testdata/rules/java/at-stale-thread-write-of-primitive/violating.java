class Flag implements Runnable {
  private boolean done;

  public void run() {
    done = true;
  }

  public boolean isDone() {
    return done;
  }
}

class Unguarded implements Runnable {
  private final java.util.concurrent.locks.ReentrantLock guard =
      new java.util.concurrent.locks.ReentrantLock();
  private boolean done;

  public void run() {
    guard.lock();
    try {
      done = false;
    } finally {
      guard.unlock();
    }
    done = true;
  }

  public boolean isDone() {
    return done;
  }
}

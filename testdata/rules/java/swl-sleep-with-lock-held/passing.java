final class Sample {
  void run(Object lock) throws Exception {
    Thread.sleep(10);
  }
}

final class Elsewhere {
  private final java.util.concurrent.ExecutorService pool = java.util.concurrent.Executors.newSingleThreadExecutor();

  synchronized void spawn() {
    new Thread(() -> {
      try {
        Thread.sleep(1);
      } catch (InterruptedException e) {
      }
    }).start();
  }

  synchronized void anonymous() {
    Thread waiter = new Thread() {
      @Override
      public void run() {
        try {
          Thread.sleep(1);
        } catch (InterruptedException e) {
        }
      }
    };
    waiter.start();
  }

  synchronized void submitted() {
    pool.submit(() -> {
      Thread.sleep(1);
      return null;
    });
    Runnable later = () -> {
      try {
        Thread.sleep(1);
      } catch (InterruptedException e) {
      }
    };
    new Thread(later).start();
  }
}

final class JoinedOutside {
  private final Object lock = new Object();

  void run() throws Exception {
    Thread worker;
    synchronized (lock) {
      worker = new Thread(() -> {
        try {
          Thread.sleep(1);
        } catch (InterruptedException e) {
        }
      });
      worker.start();
    }
    worker.join();
  }
}

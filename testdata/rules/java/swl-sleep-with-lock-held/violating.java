final class Sample {
  void run(Object lock) throws Exception {
    synchronized (lock) {
      Thread.sleep(10);
    }
  }
}

final class Here {
  synchronized void each(java.util.List<String> names) {
    names.forEach(name -> {
      try {
        Thread.sleep(1);
      } catch (InterruptedException e) {
      }
    });
  }

  synchronized void direct() {
    Runnable now = () -> {
      try {
        Thread.sleep(2);
      } catch (InterruptedException e) {
      }
    };
    now.run();
  }

  void inside() {
    new Thread(() -> {
      synchronized (this) {
        try {
          Thread.sleep(3);
        } catch (InterruptedException e) {
        }
      }
    }).start();
  }
}

final class Inline {
  void submit(Runnable task) {
    task.run();
  }

  synchronized void own() {
    submit(() -> {
      try {
        Thread.sleep(3);
      } catch (InterruptedException e) {
      }
    });
  }

  synchronized void ran() {
    new Thread(() -> {
      try {
        Thread.sleep(4);
      } catch (InterruptedException e) {
      }
    }).run();
  }

  synchronized void built() {
    Object task = new java.util.TimerTask() {
      {
        try {
          Thread.sleep(5);
        } catch (InterruptedException e) {
        }
      }

      public void run() {}
    };
  }
}

final class Waited {
  private final java.util.concurrent.ExecutorService pool = java.util.concurrent.Executors.newSingleThreadExecutor();

  synchronized void submitted() throws Exception {
    pool.submit(() -> {
      Thread.sleep(1);
      return null;
    }).get();
  }

  synchronized void held() throws Exception {
    java.util.concurrent.Future<?> done = pool.submit(() -> {
      Thread.sleep(2);
      return null;
    });
    done.get();
  }

  synchronized void joined() throws Exception {
    Thread worker = new Thread(() -> {
      try {
        Thread.sleep(3);
      } catch (InterruptedException e) {
      }
    });
    worker.start();
    worker.join();
  }
}

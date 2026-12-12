import java.util.concurrent.*;

class T {
    Object f() {
        return new ThreadPoolExecutor(10, 10, 60, TimeUnit.SECONDS, new LinkedBlockingQueue<>());
    }

    Object g() {
        return new ThreadPoolExecutor(1, 10, 60, TimeUnit.SECONDS, new LinkedBlockingQueue<>(100));
    }

    Object h(int core) {
        return new ThreadPoolExecutor(core, 10, 60, TimeUnit.SECONDS, new LinkedBlockingQueue<>());
    }

    Object i() {
        return new ThreadPoolExecutor(1, 10, 60, TimeUnit.SECONDS, new SynchronousQueue<>());
    }

    // new ThreadPoolExecutor(1, 10, 60, TimeUnit.SECONDS, new LinkedBlockingQueue<>())
    String s = "new ThreadPoolExecutor(1, 10, 60, TimeUnit.SECONDS, new LinkedBlockingQueue<>())";
}

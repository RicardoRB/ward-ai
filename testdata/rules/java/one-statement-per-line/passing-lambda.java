import java.util.List;

class Runner {
  void go(List<Runnable> jobs, StringBuilder out) {
    jobs.forEach(job -> { job.run(); });
    out.append("a");;
    jobs.forEach(job -> { throw new IllegalStateException("x"); });
    jobs.forEach(job -> {
      job.run();
      job.run();
    });
  }
}

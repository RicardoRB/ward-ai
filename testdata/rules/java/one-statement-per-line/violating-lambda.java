import java.util.List;

class Runner {
  void go(List<Runnable> jobs) {
    jobs.forEach(job -> { job.run(); job.run(); });
  }
}

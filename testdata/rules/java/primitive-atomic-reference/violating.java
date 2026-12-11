import java.util.concurrent.atomic.AtomicReference;

class Counters {
  AtomicReference<Integer> count = new AtomicReference<>(0);
  AtomicReference<Boolean> ready;

  void use(AtomicReference<Long> total) {}
}

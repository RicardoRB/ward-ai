import java.time.Duration; import java.time.Period; final class T {
  Object run(Period p, Duration d, Period q) {
    // ok
    return p.plus(q);
  }
}

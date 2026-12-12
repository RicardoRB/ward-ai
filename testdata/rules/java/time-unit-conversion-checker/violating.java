import java.util.concurrent.TimeUnit;

class T {
    long f(long n) {
        long a = TimeUnit.SECONDS.toSeconds(n);
        long b = TimeUnit.MILLISECONDS.toMillis(5);
        return a + b + TimeUnit.DAYS.toDays(n);
    }
}

import java.util.concurrent.TimeUnit;

class T {
    long f(long n) {
        long a = TimeUnit.SECONDS.toMillis(n);
        long b = TimeUnit.MINUTES.toSeconds(n);
        // TimeUnit.SECONDS.toSeconds(n)
        String s = "TimeUnit.SECONDS.toSeconds(n)";
        return a + b + other.SECONDS.toSeconds(n);
    }
}

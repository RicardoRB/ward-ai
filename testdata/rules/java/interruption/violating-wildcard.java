import java.util.concurrent.*;

abstract class Unit extends ForkJoinTask<String> { }

interface Pending extends Delayed {
    void cancel(int reason);
}

class Jobs {
    void stop(Unit unit, Pending pending) {
        unit.cancel(true);
        pending.cancel(true);
    }
}

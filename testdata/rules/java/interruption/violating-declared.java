import java.util.concurrent.Future;
import java.util.concurrent.FutureTask;
import java.util.concurrent.RunnableFuture;
import java.util.concurrent.ScheduledFuture;
import javax.swing.SwingWorker;
import vendor.Handle;
import static vendor.Tasks.cancel;

interface Deferred extends Future<String> { }

interface Stoppable extends Handle { }

class Task extends FutureTask<String> {
    Task() { super(() -> "a"); }

    void stop() {
        cancel(true);
    }

    void stopThis() {
        this.cancel(true);
    }
}

class Later extends Task { }

abstract class Slot implements RunnableFuture<String> { }

abstract class Timed implements ScheduledFuture<String> { }

abstract class Qualified extends java.util.concurrent.RecursiveAction { }

abstract class Background extends SwingWorker<String, Void> {
    protected void done() {
        cancel(true);
    }
}

abstract class Remote extends Handle { }

abstract class Sibling extends Neighbour {
    public void cancel(boolean now) { }
}

class Loop extends Loop2 { }

class Loop2 extends Task implements Runnable { }

class Outer {
    void cancel(boolean now) { }

    class Inner extends Handle {
        void stop() {
            cancel(true);
        }
    }

    Object watcher() {
        return new SwingWorker<String, Void>() {
            protected String doInBackground() {
                cancel(true);
                return "";
            }
        };
    }
}

class Jobs {
    private final Task task = new Task();

    void stop(Deferred deferred, Stoppable stoppable, Later later, Slot slot, Timed timed, Qualified qualified) {
        deferred.cancel(true);
        stoppable.cancel(true);
        later.cancel(true);
        slot.cancel(true);
        timed.cancel(true);
        qualified.cancel(true);
    }

    void other(Background background, Remote remote, Sibling sibling, Loop loop, Handle handle, Neighbour neighbour) {
        background.cancel(true);
        remote.cancel(true);
        sibling.cancel(true);
        loop.cancel(true);
        handle.cancel(true);
        neighbour.cancel(true);
    }

    void created() {
        task.cancel(true);
        new Task().cancel(true);
        var made = new Later();
        made.cancel(true);
        Future<String> held = new Task();
        held.cancel(true);
        make().cancel(true);
    }

    Task make() {
        return task;
    }
}

class Box<Upload extends Future<?>> {
    private Upload item;

    void stop(Upload given) {
        item.cancel(true);
        given.cancel(true);
    }

    <Job extends Future<?>> void generic(Job job) {
        job.cancel(true);
    }
}

class Upload {
    void cancel(boolean now) { }
}

class Job {
    void cancel(boolean now) { }
}

class Caster {
    void stop(Upload upload) {
        ((Future<?>) upload).cancel(true);
        cancel(true);
    }
}

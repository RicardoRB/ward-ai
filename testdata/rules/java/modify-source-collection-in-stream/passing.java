import java.util.List;
import java.util.stream.Collectors;

class T {
    List<Integer> values;

    void f(List<Integer> list, List<Integer> other) {
        list.stream().filter(x -> x < 5).collect(Collectors.toList()).forEach(list::remove);
        list.stream().forEach(x -> other.add(x));
        list.stream().forEach(other::add);
        list.stream().map(x -> x + 1).forEach(this::consume);
        // list.stream().forEach(list::remove);
        String s = "list.stream().forEach(list::remove);";
        list.remove(0);
    }
}

class Concurrent {
    private final Set<Integer> live = new CopyOnWriteArraySet<>();

    void f(CopyOnWriteArrayList<Integer> values) {
        values.stream().filter(x -> x < 5).forEach(values::remove);
        live.stream().forEach(live::remove);
        ConcurrentLinkedQueue<Integer> queue = new ConcurrentLinkedQueue<>();
        queue.stream().forEach(queue::remove);
    }
}

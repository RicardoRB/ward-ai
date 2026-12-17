import java.util.List;

class T {
    List<Integer> values;

    void f(List<Integer> list) {
        list.stream().filter(x -> x < 5).forEach(list::remove);
        list.stream().forEach(x -> list.add(x + 1));
        values.stream().map(x -> x * 2).filter(x -> x > 3).forEach(x -> values.remove(x));
    }
}

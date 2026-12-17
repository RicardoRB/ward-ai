import java.util.List;

class Streams {
    long count(List<String> names) {
        return names.stream().parallel().map(String::trim).count();
    }

    long again(List<String> names) {
        long total = names.stream().parallel().count();
        return total + names.stream().parallel().count();
    }

    String text() {
        // names.stream().parallel().parallel()
        return "names.stream().parallel().parallel()";
    }
}

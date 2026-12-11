import java.util.List;

class Streams {
    long count(List<String> names) {
        return names.stream().parallel().map(String::trim).parallel().count();
    }

    long mixed(List<String> names) {
        return names.stream().sequential().filter(String::isEmpty).parallel().count();
    }
}

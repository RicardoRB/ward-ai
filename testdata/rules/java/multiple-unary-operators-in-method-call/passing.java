class Counters {
    int total(int i, int j) {
        return sum(i++, j++);
    }

    int once(int i) {
        return sum(i, i++);
    }

    int nested(int i) {
        int first = i++;
        int second = i++;
        return sum(first, second);
    }

    int plain(int i) {
        return sum(i + 1, i - 1);
    }

    int sum(int a, int b) {
        return a + b;
    }

    String text() {
        // sum(i++, i++)
        return "sum(i++, i++)";
    }
}

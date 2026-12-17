class Counters {
    int total(int i) {
        return sum(i++, i++);
    }

    int mixed(int i) {
        return sum(++i, i--);
    }

    Object make(int i) {
        return new int[] {add(i++, i--)};
    }

    int sum(int a, int b) {
        return a + b;
    }

    int add(int a, int b) {
        return a + b;
    }
}

import java.util.List;

class Plain<T> {
    static class Item {
    }

    <U> U first(U value) {
        return value;
    }

    <V extends Item> V second(V value) {
        return value;
    }
}

class Unrelated {
    static class T {
    }
}

class Generic<T> {
    <T> T same(T value) {
        return value;
    }

    List<Unrelated.T> list;
}

class Header<Item> {
}

class Notes<N> {
    // class Item<Item> {}
    String text = "class Item<Item> {}";
}

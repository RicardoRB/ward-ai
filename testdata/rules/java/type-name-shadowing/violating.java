import java.util.Map.Entry;

class Shadows<Entry> {
    static class Item {
    }

    <Item> Item first(Item value) {
        return value;
    }

    static class Inner<Shadows> {
    }
}

class Local {
}

class Other<Local> {
}

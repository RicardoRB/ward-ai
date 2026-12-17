@AutoValue
abstract class Card {
    static Card create(int n) {
        return new AutoValue_Card(n);
    }

    // new AutoValue_Card(1)
    String text = "new AutoValue_Card(1)";

    @AutoValue.Builder
    abstract static class Builder {
        Object make() {
            return new AutoValue_Card(1);
        }
    }
}

class Plain {
    Object make() {
        return Card.create(1);
    }
}

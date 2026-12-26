class QualifiedRecordPatterns {
    int read(Object value) {
        if (value instanceof Shape.Point(int x, int y)) {
            return x + y;
        }
        if (value instanceof com.example.Shape.Box<?>(var held) && held != null) {
            return 1;
        }
        if (value instanceof Pair(Shape.Point(var x, var y), Pair(_, Shape.Deep.Leaf(var z)))) {
            return z;
        }
        return switch (value) {
            case Shape.Point(var x, var y) when x > Math.abs(y) -> x;
            case Shape.Empty(), Shape.Gone() -> 0;
            case Pair(Shape.Empty(), var other) -> other.hashCode();
            default -> -1;
        };
    }

    void write(Object value) {
        switch (value) {
            case Shape . /* qualified */ Point(final int x, var y):
                use(x);
                break;
            default:
                break;
        }
    }
}

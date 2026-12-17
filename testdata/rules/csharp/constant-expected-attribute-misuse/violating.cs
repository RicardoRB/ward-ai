using System.Diagnostics.CodeAnalysis;

public static class Bounds
{
    public static void Decimal([ConstantExpected] decimal value) { }

    public static void Inverted([ConstantExpected(Max = 0, Min = 1)] int value) { }

    public static void TooWide([ConstantExpected(Min = long.MinValue)] int value) { }

    public static void Narrow([ConstantExpected(Max = 300)] byte value) { }

    public static void Text([ConstantExpected(Min = "a")] char value) { }

    public static void Object([ConstantExpected] object value) { }

    public static void Array([ConstantExpected] int[] values) { }
}

public static class Callers
{
    public static void Take([ConstantExpected] int size) { }

    public static void Pass(int size)
    {
        Take(size);
    }

    public static void Local()
    {
        int size = Compute();
        Take(size);
        Take(Compute());
    }

    private static int Compute() => 3;
}

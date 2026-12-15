using System;
using System.Diagnostics.CodeAnalysis;

public enum Mode { Fast, Slow }

public static class Bounds
{
    public static void Ordered([ConstantExpected(Min = 0, Max = 1)] int value) { }

    public static void Whole([ConstantExpected(Min = int.MinValue, Max = int.MaxValue)] int value) { }

    public static void Letter([ConstantExpected(Min = 'a', Max = 'z')] char value) { }

    public static void Choice([ConstantExpected] Mode mode) { }

    public static void Flag([ConstantExpected] bool flag) { }

    public static void Name([ConstantExpected] string name) { }

    public static void Ratio([ConstantExpected(Min = 0.5, Max = 2)] double ratio) { }

    public static void Generic<T>([ConstantExpected] T value) { }

    public static void Plain(decimal value, object other, int[] values) { }
}

public static class Callers
{
    private const int Fixed = 4;

    public static void Take([ConstantExpected] int size) { }

    public static void Forward([ConstantExpected] int size)
    {
        Take(size);
    }

    public static void Literals()
    {
        const int Local = 5;
        Take(3);
        Take(Fixed);
        Take(Local);
        Take(int.MaxValue);
        Take(sizeof(int));
    }

    public static void Unmarked(int size)
    {
        Plain(size);
    }

    private static void Plain(int size) { }
}

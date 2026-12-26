public static class Helpers
{
    public static int Twice(int value) => value * 2;
}

public class Mixed
{
    public static int Count;

    public int Value { get; set; }
}

public class Derived : Base
{
    public static int Count;
}

public abstract class Template
{
    public static int Count;
}

internal class Hidden
{
    public static int Count;
}

public class Empty
{
}

public class OnlyConstructor
{
    public OnlyConstructor()
    {
    }
}

public partial class Split
{
    public static int Count;
}

public class WithNested
{
    public static int Count;

    public class Inner
    {
    }
}

public class Counter
{
    private Counter()
    {
    }

    public static int Count;
}

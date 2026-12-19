public class Person
{
    public string Name { get; set; }
    private readonly int age = 1;

    public int Age() => age;
    public static readonly int Count = 0;
}

public class Outer
{
    private struct Part { public int X; }
    internal struct Info { public int Y; }
    struct Implicit { public int W; }
    protected class Guarded
    {
        private class Deep { public int V; }
    }
    private protected int narrow;
}

internal class Hidden
{
    public int Open;
    protected int Guard;
}

class DefaultInternal
{
    public int Open;
}

// public string Name;
public static class Ward1032
{
    public const string InAString = "public string Name;";
}

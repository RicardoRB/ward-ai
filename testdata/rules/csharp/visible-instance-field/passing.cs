public class Person
{
    public string Name { get; set; }
    private int age;
    public static int Count;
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
    private protected int Narrow;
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
public class Ward1032
{
    public const string InAString = "public string Name;";
}

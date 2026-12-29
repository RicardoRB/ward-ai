public class Service
{
    private readonly string name;
    private readonly int size;

    public Service(string name, int size)
    {
        this.name = name;
        this.size = size;
    }
}

public class Base
{
    protected Base(int id) { }
}

public class Child : Base
{
    public string Label { get; }

    public Child(int id, string label) : base(id)
    {
        Label = label;
    }
}

internal sealed class Hidden
{
    private readonly string name;

    public Hidden(string name)
    {
        this.name = name;
    }
}

public struct Point
{
    public int X { get; private set; }
    public int Y { get; init; }

    public Point(int x, int y)
    {
        X = x;
        Y = y;
    }
}

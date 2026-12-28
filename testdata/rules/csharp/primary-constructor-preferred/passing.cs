public class Service(string name)
{
    private readonly string name = name;
}

public class Computed
{
    private readonly int size;

    public Computed(int size)
    {
        this.size = size * 2;
    }
}

public class Logging
{
    private readonly string name;

    public Logging(string name)
    {
        this.name = name;
        System.Console.WriteLine(name);
    }
}

public class Two
{
    private readonly string name;

    public Two(string name)
    {
        this.name = name;
    }

    public Two() : this("x") { }
}

public class Chained
{
    private readonly string name;
    private readonly int size;

    public Chained(string name) : this(name, 0) { }

    public Chained(string name, int size)
    {
        this.name = name;
        this.size = size;
    }
}

public partial class Split
{
    private readonly string name;

    public Split(string name)
    {
        this.name = name;
    }
}

public class Empty
{
    public Empty() { }
}

public class Unknown
{
    public Unknown(string name)
    {
        other = name;
    }
}

public class Factory
{
    private readonly string name;

    private Factory(string name)
    {
        this.name = name;
    }
}

public class Implicit
{
    private readonly string name;

    Implicit(string name)
    {
        this.name = name;
    }
}

public class Friend
{
    private readonly string name;

    internal Friend(string name)
    {
        this.name = name;
    }
}

public class Inherited
{
    private readonly string name;

    protected Inherited(string name)
    {
        this.name = name;
    }
}

public class Either
{
    private readonly string name;

    protected internal Either(string name)
    {
        this.name = name;
    }
}

public class Narrow
{
    private readonly string name;

    private protected Narrow(string name)
    {
        this.name = name;
    }
}

public class Marked
{
    private readonly string name;

    [System.Obsolete]
    public Marked(string name)
    {
        this.name = name;
    }
}

public record Entry
{
    public string Name { get; }

    public Entry(string name)
    {
        Name = name;
    }
}

public record struct Pair
{
    public int Left { get; }

    public Pair(int left)
    {
        Left = left;
    }
}

public class Registry
{
    private static string last;

    public Registry(string name)
    {
        last = name;
    }
}

public class Guarded
{
    private string name;

    public string Name
    {
        get => name;
        set => name = value ?? "";
    }

    public Guarded(string given)
    {
        Name = given;
    }
}

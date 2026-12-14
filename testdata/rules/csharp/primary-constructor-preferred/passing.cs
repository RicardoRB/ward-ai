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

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

public class Person
{
    public string Name;
    public int Age;
}

public class Base
{
    protected readonly object Sync = new();
    protected internal int Shared;

    public class Inner
    {
        public int Z;
    }
}

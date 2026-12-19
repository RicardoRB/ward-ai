public class Person
{
    private readonly string name = "a";
    readonly int age = 1;
    private static readonly int Total = 2;

    public string Describe() => name + age + Total;
}
public sealed record Settings(string Name)
{
    public static readonly Settings Empty = new Settings("");
}
public class Holder
{
    public const int Limit = 3;
    protected readonly static int Other = 1;
}
public struct Point
{
    public int X;
}
public class Region
{
#pragma warning disable SA1401
    public int Count;
#pragma warning restore SA1401
}

// public string Name;
public class Ward1032
{
    public const string InAString = "public string Name;";
}

public class Person
{
    private string name;
    int age;
    private static int total;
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

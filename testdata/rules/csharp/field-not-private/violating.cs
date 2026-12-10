public class Person
{
    public string Name;
    internal int age;
    protected static int total;
}
public class Box
{
    public int Count;
    public static int Total;
}
public class Other
{
#pragma warning disable SA1133
    public int A;
#pragma warning disable SA1401
#pragma warning restore SA1401
    public int B;
}

public class Person
{
    public void Run(int value, string name, int @operator)
    {
    }
}

public record Point(int X, int Y);

public class Discards
{
    public void Run(int _, string __, System.Func<int, int, int> pick)
    {
        System.Func<int, int, int> first = (_, __) => 1;
        System.Func<int, int> second = delegate (int _) { return 1; };
    }
}

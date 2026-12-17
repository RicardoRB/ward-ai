public class Calculator
{
    private int total;

    public int Square(int x)
    {
        return x * x;
    }

    private string Describe(int x)
    {
        var text = "value";
        return text + x;
    }

    private int Helper() => Twice(3);

    private static int Twice(int x)
    {
        return x * 2;
    }

    public int Plus(int x)
    {
        return Twice(x) + 1;
    }
}

public class Holder(string label)
{
    public int Plain(int x)
    {
        return x + 1;
    }
}

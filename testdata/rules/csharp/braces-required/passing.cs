public class Flow
{
    public void Run(int value)
    {
        if (value > 0)
        {
            Work();
        }
        else if (value < 0)
        {
            Rest();
        }
        while (value > 0)
        {
            value--;
        }
    }
}

// Work();
public class Ward1032
{
    public const string InAString = "Work();";
}

public class StackedUsings
{
    public void Run()
    {
        using (var first = Open())
        using (var second = Open())
        {
            Work();
        }
    }
}

public class CheckedBodies
{
    public int Sum(int[] items)
    {
        int total = 0;
        foreach (var item in items)
            checked
            {
                total += item;
            }
        return total;
    }
}

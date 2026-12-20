using System.Collections.Generic;

public class Table
{
    public Dictionary<string, int> Make(string key)
    {
        return new Dictionary<string, int> { ["a"] = 1, ["b"] = 2, [key] = 3, [key] = 4 };
    }

    public Dictionary<int, int> MakeNumbers()
    {
        var first = new Dictionary<int, int> { [1] = 1, [2] = 2 };
        var second = new Dictionary<int, int> { [1] = 1 };
        return first;
    }

    public int[] Array()
    {
        return new int[] { 1, 1, 2 };
    }
}

public class Nested
{
    public Dictionary<string, Dictionary<string, int>> Targets()
    {
        return new Dictionary<string, Dictionary<string, int>>
        {
            ["card"] = new() { ["Type"] = 1, ["Number"] = 2 },
            ["db"] = new() { ["Type"] = 3, ["Host"] = 4 },
        };
    }

    public Dictionary<string, Dictionary<string, int>> Explicit()
    {
        return new Dictionary<string, Dictionary<string, int>>
        {
            ["a"] = new Dictionary<string, int>() { ["Type"] = 1 },
            ["b"] = new Dictionary<string, int>() { ["Type"] = 2 },
        };
    }

    public Holder Objects()
    {
        return new Holder { Map = { ["a"] = 1 }, Other = { ["a"] = 2 } };
    }

    public Dictionary<string, int>[] Arrays()
    {
        return new[] { new Dictionary<string, int> { ["k"] = 1 }, new Dictionary<string, int> { ["k"] = 2 } };
    }
}

public class Holder
{
    public Dictionary<string, int> Map { get; } = new();

    public Dictionary<string, int> Other { get; } = new();
}

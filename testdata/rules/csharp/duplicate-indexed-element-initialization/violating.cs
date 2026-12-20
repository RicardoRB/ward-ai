using System.Collections.Generic;

public class Table
{
    public Dictionary<string, int> Make()
    {
        return new Dictionary<string, int> { ["a"] = 1, ["b"] = 2, ["a"] = 3 };
    }

    public Dictionary<int, int> MakeNumbers()
    {
        return new Dictionary<int, int>() { [1] = 1, [1] = 2 };
    }
}

public class Nested
{
    public Dictionary<string, Dictionary<string, int>> Inner()
    {
        return new Dictionary<string, Dictionary<string, int>>
        {
            ["card"] = new() { ["Type"] = 1, ["Type"] = 2 },
            ["db"] = new() { ["Type"] = 3 },
        };
    }

    public Dictionary<string, Dictionary<string, int>> Outer()
    {
        return new Dictionary<string, Dictionary<string, int>>
        {
            ["a"] = new() { ["Type"] = 1 },
            ["a"] = new() { ["Type"] = 2 },
        };
    }
}

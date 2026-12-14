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

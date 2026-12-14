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

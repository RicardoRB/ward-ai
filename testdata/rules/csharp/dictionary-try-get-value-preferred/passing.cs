using System;
using System.Collections.Generic;

public class Table
{
    public bool ContainsKey(string key)
    {
        return true;
    }

    public int this[string key] => 1;
}

public class Lookup
{
    public int Run(Dictionary<string, int> map, Table table, string key, string other)
    {
        if (map.ContainsKey(key))
        {
            map[key] = 1;
            map[key]++;
        }
        if (map.ContainsKey(key))
        {
            return map[other];
        }
        if (map.ContainsKey(Next()))
        {
            return map[Next()];
        }
        if (map.ContainsKey(key))
        {
            Func<int> read = () => map[key];
        }
        if (table.ContainsKey(key))
        {
            return table[key];
        }
        return map.TryGetValue(key, out var value) ? value : 0;
    }

    private static string Next()
    {
        return "a";
    }
}

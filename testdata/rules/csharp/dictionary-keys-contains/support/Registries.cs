using System.Collections.Generic;

public class Registry : Dictionary<string, int>
{
}

public class Catalog : Registry
{
}

public class Ranking : SortedDictionary<string, int>
{
}

public class Aliases : Dictionary<string, int>
{
    public new List<string> Keys { get; } = new();
    public new List<int> Values { get; } = new();
}

public class Insensitive : Dictionary<string, int>
{
    public new bool ContainsKey(string key) => TryGetValue(key.ToLower(), out _);
    public new bool ContainsValue(int value) => false;
}

public class Derived : Insensitive
{
}

public class Box : Missing.Package.Table<string, int>
{
}

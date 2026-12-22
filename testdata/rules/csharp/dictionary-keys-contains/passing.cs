using System;
using System.Collections.Generic;
using System.Linq;

public class Lookup
{
    public bool Check(Dictionary<string, int> map)
    {
        return map.ContainsKey("a") || map.ContainsValue(3) || map.Keys.Count > 0;
    }

    // map.Keys.Contains("a");
    private string text = "map.Keys.Contains(\"a\");";
}

public record Listing(string Name, IReadOnlyList<string> Keys);

public class Shelf
{
    public List<string> Keys { get; } = new();
    public string[] Values { get; } = Array.Empty<string>();
}

public interface IIndex
{
    IList<int> Keys { get; }
}

public class Users
{
    private readonly Dictionary<string, int> map = new();

    public bool Check(Listing listing, Shelf shelf, IIndex index, string key, Missing.Package.Registry registry)
    {
        return listing.Keys.Contains(key, StringComparer.Ordinal)
            || listing.Keys.Contains(key)
            || shelf.Keys.Contains(key)
            || shelf.Values.Contains(key)
            || index.Keys.Contains(3)
            || registry.Keys.Contains(key)
            || map.Keys.Contains(key, StringComparer.Ordinal)
            || map.Comparer.Contains(key)
            || map.Keys.ToList().Contains(key);
    }
}

// classes of support/Registries.cs that hide the lookup, or whose base is not known
public class Hidden
{
    public bool Check(Aliases aliases, Insensitive insensitive, Derived derived, Box box, string key)
    {
        return aliases.Keys.Contains(key)
            || aliases.Values.Contains(1)
            || insensitive.Keys.Contains(key)
            || insensitive.Values.Contains(1)
            || derived.Keys.Contains(key)
            || box.Keys.Contains(key);
    }
}

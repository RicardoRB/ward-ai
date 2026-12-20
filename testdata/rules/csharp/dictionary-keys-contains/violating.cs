using System.Collections.Generic;
using System.Linq;

public class Lookup
{
    public bool Check(Dictionary<string, int> map)
    {
        return map.Keys.Contains("a") || map.Values.Contains(3);
    }
}

public class Interfaces
{
    private readonly Dictionary<int, string> names = new();
    private SortedDictionary<int, string> ordered { get; } = new();

    public Interfaces(IDictionary<string, int> writable, IReadOnlyDictionary<string, int> readOnly)
    {
        Writable = writable;
        ReadOnly = readOnly;
    }

    public IDictionary<string, int> Writable { get; }
    public IReadOnlyDictionary<string, int> ReadOnly { get; }

    public bool Check(string key, int number)
    {
        var local = new Dictionary<string, int>();
        return Writable.Keys.Contains(key)
            || ReadOnly.Values.Contains(number)
            || names.Keys.Contains(number)
            || ordered.Keys.Contains(number)
            || local.Keys.Contains(key)
            || this.Writable.Keys.Contains(key);
    }
}

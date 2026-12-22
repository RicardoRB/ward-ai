using System.Collections.Generic;
using System.Linq;

public class Listed
{
    private readonly List<string> Keys = new();
    public bool Has(string key) => Keys.Contains(key);
}

public class Local : Dictionary<string, int>
{
    public bool Has(List<string> Keys, string key) => Keys.Contains(key);

    public bool Seen(string key)
    {
        var Values = new List<string>();
        return Values.Contains(key);
    }
}

public class Hiding : Dictionary<string, int>
{
    public new List<string> Keys { get; } = new();
    public bool Has(string key) => Keys.Contains(key);
}

public class Looking : Dictionary<string, int>
{
    public new bool ContainsKey(string key) => base.ContainsKey(key.ToLower());
    public bool Has(string key) => Keys.Contains(key);
}

public class Unknown : Missing.Package.Table<string, int>
{
    public bool Has(string key) => Keys.Contains(key);
}

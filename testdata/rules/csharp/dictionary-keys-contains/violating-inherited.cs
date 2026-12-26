using System.Collections.Generic;
using System.Linq;

public class Table : Dictionary<string, int>
{
    public bool Has(string key) => Keys.Contains(key);

    public bool Worth(int value)
    {
        return Values.Contains(value);
    }
}

public class Deeper : Table
{
    public bool Seen(string key) => Keys.Contains(key);
}

using System.Collections.Generic;
using System.Linq;

public class Lookup
{
    public bool Check(Dictionary<string, int> map)
    {
        return map.Keys.Contains("a") || map.Values.Contains(3);
    }
}

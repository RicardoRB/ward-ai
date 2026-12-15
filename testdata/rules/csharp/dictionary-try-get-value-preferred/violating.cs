using System.Collections.Generic;

public class Lookup
{
    public int Run(Dictionary<string, int> map, string key)
    {
        if (map.ContainsKey(key))
        {
            return map[key] + 1;
        }
        if (map.ContainsKey("total"))
        {
            var total = map["total"];
            map["total"] = total + 1;
        }
        return 0;
    }
}

using System.Collections.Generic;

public class Lookup
{
    public bool Check(Dictionary<string, int> map)
    {
        return map.ContainsKey("a") || map.ContainsValue(3) || map.Keys.Count > 0;
    }

    // map.Keys.Contains("a");
    private string text = "map.Keys.Contains(\"a\");";
}

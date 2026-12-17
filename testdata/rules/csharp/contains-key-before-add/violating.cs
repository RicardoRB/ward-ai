using System.Collections.Generic;

public class Cache
{
    private Dictionary<string, int> map = new Dictionary<string, int>();

    public void Put(string key, int value)
    {
        if (!map.ContainsKey(key))
            map.Add(key, value);

        if (!map.ContainsKey(key))
        {
            map.Add(key, value + 1);
        }
    }
}

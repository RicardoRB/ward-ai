using System.Collections.Generic;

public class Cache
{
    private Dictionary<string, int> map = new Dictionary<string, int>();

    public void Drop(string key, string other)
    {
        if (map.ContainsKey(key))
            map.Remove(key);

        if (map.ContainsKey(other))
        {
            map.Remove(other);
        }
    }
}

using System.Collections.Generic;

public class Cache
{
    private Dictionary<string, int> map = new Dictionary<string, int>();

    public void Put(string key, string other, int value)
    {
        map.TryAdd(key, value);

        if (!map.ContainsKey(key))
        {
            Log();
            map.Add(key, value);
        }

        if (!map.ContainsKey(key))
            map.Add(other, value);

        if (map.ContainsKey(key))
            map.Add(key, value);
    }

    private void Log() { }

    // if (!map.ContainsKey(key)) map.Add(key, value);
    private string text = "if (!map.ContainsKey(key)) map.Add(key, value);";
}

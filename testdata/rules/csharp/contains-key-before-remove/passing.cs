using System.Collections.Generic;

public class Cache
{
    private Dictionary<string, int> map = new Dictionary<string, int>();

    public void Drop(string key, string other)
    {
        map.Remove(key);

        if (map.ContainsKey(key))
        {
            Log();
            map.Remove(key);
        }

        if (map.ContainsKey(key))
            map.Remove(other);
    }

    private void Log() { }

    // if (map.ContainsKey(key)) map.Remove(key);
    private string text = "if (map.ContainsKey(key)) map.Remove(key);";
}

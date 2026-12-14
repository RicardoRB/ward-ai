public class Reader
{
    public int Read(string text)
    {
        int value;
        if (int.TryParse(text, out value))
        {
            return value;
        }

        return 0;
    }

    public bool Statement(string text)
    {
        int value;
        return int.TryParse(text, out value);
    }

    public string Assigned(System.Collections.Generic.Dictionary<string, string> map)
    {
        string found;
        var ok = map.TryGetValue("k", out found);
        return ok ? found : null;
    }
}

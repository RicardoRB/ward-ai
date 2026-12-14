public class Reader
{
    public int Inline(string text)
    {
        if (int.TryParse(text, out int value))
        {
            return value;
        }

        return 0;
    }

    public int Loop(string[] items)
    {
        int value;
        while (int.TryParse(items[0], out value))
        {
            items = null;
        }

        return value;
    }

    public int Separated(string text)
    {
        int value;
        Log(text);
        return int.TryParse(text, out value) ? value : 0;
    }

    public int Initialized(string text)
    {
        int value = 1;
        return int.TryParse(text, out value) ? value : 0;
    }

    public int Closure(string text)
    {
        int value;
        System.Func<bool> read = () => int.TryParse(text, out value);
        return read() ? 1 : 0;
    }

    public int Two(string a, string b)
    {
        int x, y;
        return int.TryParse(a, out x) && int.TryParse(b, out y) ? x + y : 0;
    }

    private static void Log(string text) { }
}

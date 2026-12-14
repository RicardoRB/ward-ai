public class Parser
{
    public int Read(string text, out int value)
    {
        value = 0;
        return text.Length;
    }

    protected void Split(string text, out string head, out string tail)
    {
        head = text;
        tail = text;
    }
}

public static class Checks
{
    public static void Fill(this string source, out string result)
    {
        result = source;
    }
}

public abstract class Base
{
    public abstract void Fill(out int value);
}

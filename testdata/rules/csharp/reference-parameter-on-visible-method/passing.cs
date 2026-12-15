using System;
using System.Runtime.InteropServices;

public class Parser
{
    public bool TryParse(string text, out int value)
    {
        value = 0;
        return true;
    }

    public void ByValue(string text, int count)
    {
    }

    public void Readonly(in int value)
    {
    }

    private void Hidden(ref string text)
    {
    }

    internal void Inside(out string text)
    {
        text = null;
    }

    [DllImport("native")]
    public static extern void Native(ref int value);
}

internal class Helper
{
    public void Replace(ref string text)
    {
    }
}

public class Derived : Parser
{
    public override string ToString()
    {
        return "";
    }
}

public interface ISink
{
    void Take(out string text);
}

public class Sink : ISink
{
    public void Take(out string text)
    {
        text = "";
    }
}

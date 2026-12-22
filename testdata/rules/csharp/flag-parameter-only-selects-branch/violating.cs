using System;

public class Violating
{
    public void Save(string name, bool overwrite)
    {
        if (overwrite)
        {
            Console.WriteLine("replace " + name);
        }
        else
        {
            Console.WriteLine("create " + name);
        }
    }

    protected string Label(bool upper)
    {
        return !upper ? "name" : "NAME";
    }

    internal static int Count(int items, bool skipFirst = false)
    {
        if (!skipFirst) { return items; }
        return items - 1;
    }

    public void Use()
    {
        Save("a", true);
        var text = Label(upper: false);
        var count = Count(3, true);
    }
}

// every method below is only called from support/Callers.cs
public class Renderer
{
    public void Draw(string text, bool bold)
    {
        if (bold) { Console.WriteLine(text); }
    }

    public void Clear(bool all)
    {
        if (all) { Console.WriteLine("all"); }
    }

    public void Scroll(bool up)
    {
        if (up) { Console.WriteLine("up"); }
    }

    public static void Beep(bool loud)
    {
        if (loud) { Console.WriteLine("BEEP"); }
    }

    public void Move(bool fast)
    {
        if (fast) { Console.WriteLine("fast"); }
    }

    public void Paint(bool deep)
    {
        if (deep) { Console.WriteLine("deep"); }
    }

    public void Zoom(bool close)
    {
        if (close) { Console.WriteLine("close"); }
    }
}

public partial class Dashboard
{
    public void Show(bool dim)
    {
        if (dim) { Console.WriteLine("dim"); }
    }
}

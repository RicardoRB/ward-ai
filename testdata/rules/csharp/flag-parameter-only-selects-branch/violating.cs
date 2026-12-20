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

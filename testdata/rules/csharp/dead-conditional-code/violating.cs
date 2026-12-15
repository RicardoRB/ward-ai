using System;
using System.Collections.Generic;

public class Checks
{
    public int Created()
    {
        var list = new List<int>();
        if (list == null)
        {
            return -1;
        }
        return list.Count;
    }

    public string Guarded(string name)
    {
        if (name == null)
        {
            throw new ArgumentNullException(nameof(name));
        }
        if (name is null)
        {
            return "";
        }
        return name != null ? name : "";
    }

    public int Literal()
    {
        var text = "abc";
        return text is not null ? 1 : 0;
    }

    public void InLoop(string name, int count)
    {
        while (count-- > 0)
        {
            if (name == null)
            {
                continue;
            }
            Console.WriteLine(name == null);
        }
    }
}

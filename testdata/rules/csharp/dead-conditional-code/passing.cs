using System;
using System.Collections.Generic;

public class Checks
{
    public int Reassigned()
    {
        var list = new List<int>();
        list = null;
        return list == null ? 0 : 1;
    }

    public int ByReference()
    {
        var list = new List<int>();
        Reset(ref list);
        return list == null ? 0 : 1;
    }

    public string Single(string name)
    {
        if (name == null)
        {
            return "";
        }
        return name;
    }

    public string BeforeTheGuard(string name)
    {
        var missing = name == null;
        if (name == null)
        {
            throw new ArgumentNullException(nameof(name));
        }
        return missing ? "" : name;
    }

    public string BranchContinues(string name)
    {
        if (name == null)
        {
            Console.WriteLine("missing");
        }
        return name == null ? "" : name;
    }

    public string WithElse(string name)
    {
        if (name == null)
        {
            return "";
        }
        else
        {
            Console.WriteLine(name);
        }
        return name;
    }

    public string Changed(string name)
    {
        if (name == null)
        {
            throw new ArgumentNullException(nameof(name));
        }
        name = Read();
        return name == null ? "" : name;
    }

    public string OtherVariable(string first, string second)
    {
        if (first == null)
        {
            return "";
        }
        return second == null ? first : second;
    }

    public string FromCall()
    {
        var text = Read();
        return text == null ? "" : text;
    }

    public bool CapturedWrite()
    {
        var list = new List<int>();
        Action clear = () => list = null;
        clear();
        return list == null;
    }

    private static void Reset(ref List<int> list)
    {
        list = null;
    }

    private static string Read() => null;
}

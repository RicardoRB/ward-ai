using System.Collections.Generic;

public class Registry
{
    private static readonly List<string> Names = new List<string>();
    private static int count;
    private int instance;

    static Registry()
    {
        Names.Add("a");
        count = 1;
    }
}

public class Empty
{
    static Empty()
    {
    }
}

public class Branch
{
    private static int count;

    static Branch()
    {
        if (count == 0)
        {
            count = 1;
        }
    }
}

public class Foreign
{
    static Foreign()
    {
        Other.Value = 1;
    }
}

public partial class Split
{
    static Split()
    {
        shared = 1;
    }
}

public class Constructor
{
    private static int count;

    public Constructor()
    {
        count = 1;
    }
}

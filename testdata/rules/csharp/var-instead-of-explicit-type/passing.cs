using System.Collections.Generic;

public class Lists
{
    public void Run(object source)
    {
        var names = new List<string>();
        IList<string> view = new List<string>();
        object boxed = new Lists();
        var text = (string)source;
        string other = source.ToString();
        List<string> target = new();
        int count = 0;
    }
}

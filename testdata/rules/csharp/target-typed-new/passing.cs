using System.Collections.Generic;

public class Lists
{
    private List<int> items = new();
    private IList<int> other = new List<int>();

    public void Run()
    {
        var names = new List<string>();
        List<string> typed = new();
        object boxed = new Lists();
    }

    // private List<int> items = new List<int>();
    private string text = "List<int> items = new List<int>();";
}

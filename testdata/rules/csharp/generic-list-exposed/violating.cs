using System.Collections.Generic;

public class Registry
{
    public List<int> Items;
    public List<string> Names { get; set; }

    public List<int> Snapshot()
    {
        return new List<int>();
    }

    protected void Fill(List<string> target) { }

    public Registry(List<int> seed) { }
}

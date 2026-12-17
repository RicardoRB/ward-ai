using System.Collections.Generic;

public class Seen
{
    private readonly HashSet<string> names = new HashSet<string>();

    public void Record(ISet<int> ids, HashSet<string> sorted, string name, int id)
    {
        if (!names.Contains(name)) names.Add(name);
        if (!ids.Contains(id))
        {
            ids.Add(id);
        }
        if (sorted.Contains(name)) { sorted.Remove(name); }
        if (!this.names.Contains("x")) this.names.Add("x");
    }
}

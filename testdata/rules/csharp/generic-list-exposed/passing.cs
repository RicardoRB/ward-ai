using System.Collections.Generic;
using System.Collections.ObjectModel;

public class Registry
{
    private List<int> items = new();
    internal List<int> Internal { get; set; }
    public IList<int> Items => items;
    public Collection<string> Names { get; set; }
    public IEnumerable<int> Snapshot() => items;
    public int[] Array(IReadOnlyList<int> source) => source.ToArray();
    private protected List<int> Hidden;
}

internal class Hidden
{
    public List<int> Items;
}

public class Sub : Registry
{
    public override string ToString() => "";
}

public interface ISource
{
    List<int> Load();
}

public class Source : ISource
{
    public List<int> Load() => new();
}

public class Unknown : Missing
{
    public List<int> Items;
}

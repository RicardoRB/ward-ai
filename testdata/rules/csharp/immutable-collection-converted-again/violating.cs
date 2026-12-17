using System.Collections.Generic;
using System.Collections.Immutable;

public class Copies
{
    public void Run(ImmutableList<int> list, ImmutableArray<int> array, ImmutableHashSet<string> set)
    {
        var a = list.ToImmutableList();
        var b = array.ToImmutableArray();
        var c = set.ToImmutableHashSet();
    }
}

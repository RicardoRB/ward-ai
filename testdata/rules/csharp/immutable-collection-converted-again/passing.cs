using System;
using System.Collections.Generic;
using System.Collections.Immutable;

public class Copies
{
    public void Run(ImmutableList<int> list, List<int> plain, ImmutableHashSet<string> set)
    {
        var a = plain.ToImmutableList();
        var b = list.ToImmutableArray();
        var c = set.ToImmutableHashSet(StringComparer.Ordinal);
        var d = ImmutableList.CreateRange(plain);
    }
}

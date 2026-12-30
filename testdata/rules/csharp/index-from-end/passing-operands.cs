using System;
using System.Collections.Generic;
using System.Linq;
using System.Linq.Expressions;

public class Ring
{
    public int Count => 1;

    public int this[object key] => 0;
}

public class Indexed
{
    public int ByNumber(Dictionary<int, int> byNumber) => byNumber[byNumber.Count - 1];

    public int Sorted(SortedList<int, int> ranked) => ranked[ranked.Count - 1];

    public int Own(Ring ring) => ring[ring.Count - 1];

    public Expression<Func<int[], int>> Last() => items => items[items.Length - 1];

    public IQueryable<int> Ends(IQueryable<int[]> query) => query.Select(a => a[a.Length - 1]);
}

public class Counted
{
    public int Unknown(Missing.Source source)
    {
        var read = source.Read();
        return read[read.Count - 1];
    }
}

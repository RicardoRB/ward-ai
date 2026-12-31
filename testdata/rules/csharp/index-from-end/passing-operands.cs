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

public class NotGiven
{
    public int Looped(Missing.Source source)
    {
        foreach (var each in source.Maps)
        {
            var keys = each.Keys.ToList();
            return each[each.Count - 1];
        }
        return 0;
    }

    public int Given(Missing.Source source)
    {
        if (source.Find(out var found))
        {
            var keys = found.Keys.ToList();
            return found[found.Count - 1];
        }
        return 0;
    }

    public int Held(Missing.Source source)
    {
        using (var held = source.Open())
        {
            var keys = held.Keys.ToList();
            return held[held.Count - 1];
        }
    }

    public int Used(Missing.Source source, List<int> numbers)
    {
        using (var held = source.Open()) numbers.ToList();
        using (var second = source.Open()) return second[second.Count - 1];
    }
}

using System;
using System.Collections.Generic;

public class Tails
{
    public char Text(string word) => word[word.Length - 1];

    public int Listed(IReadOnlyList<int> values) => values[values.Count - 1];

    public int Spanned(Span<int> window) => window[window.Length - 1];
}

public class Locals
{
    public int Listed(IEnumerable<int> source)
    {
        var listed = source.ToList();
        return listed[listed.Count - 1];
    }

    public int Unknown(Missing.Source source)
    {
        var read = source.Read();
        return read[read.Length - 1];
    }
}

public class Awaited
{
    public async Task<int> Listed(IQueryable<int> query, Missing.Source other, CancellationToken token)
    {
        var all = await query.ToListAsync();
        var some = await query.ToListAsync(token);
        var last = other.Counters[other.Counters.Length - 1];
        return all[all.Count - 1] + some[some.Count - 1] + last;
    }
}

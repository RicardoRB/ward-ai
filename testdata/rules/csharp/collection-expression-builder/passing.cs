using System.Collections.Generic;
using System.Collections.Immutable;
using System.Linq;

class Builders
{
    ImmutableArray<int> Looped(IEnumerable<int> source)
    {
        var builder = ImmutableArray.CreateBuilder<int>();
        foreach (var item in source)
        {
            builder.Add(item);
        }
        return builder.ToImmutable();
    }

    ImmutableArray<int> Inspected()
    {
        var builder = ImmutableArray.CreateBuilder<int>();
        builder.Add(1);
        var size = builder.Count;
        return builder.ToImmutable();
    }

    ImmutableArray<int> TwiceBuilt()
    {
        var builder = ImmutableArray.CreateBuilder<int>();
        builder.Add(1);
        var first = builder.ToImmutable();
        builder.Add(2);
        return builder.ToImmutable();
    }

    ImmutableArray<int> Moved()
    {
        var builder = ImmutableArray.CreateBuilder<int>(4);
        builder.Add(1);
        Fill(builder);
        return builder.ToImmutable();
    }

    void Fill(ImmutableArray<int>.Builder target)
    {
    }

    void Fluent(IEnumerable<int> source, int[] items)
    {
        List<int> mapped = source.Select(x => x + 1).ToList();
        List<int> copy = items.ToList();
        var inferred = new[] { 1, 2 }.ToList();
        int[,] grid = new int[,] { { 1 } };
    }
}

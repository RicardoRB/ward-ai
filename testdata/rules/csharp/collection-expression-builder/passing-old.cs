using System.Collections.Generic;
using System.Collections.Immutable;
using System.Linq;

class Builders
{
    ImmutableArray<int> Filled(int seed)
    {
        var builder = ImmutableArray.CreateBuilder<int>();
        builder.Add(seed);
        builder.AddRange(new[] { 1, 2 });
        return builder.ToImmutable();
    }

    ImmutableList<string> Names()
    {
        var names = ImmutableList.CreateBuilder<string>();
        names.Add("a");
        ImmutableList<string> result = names.ToImmutable();
        return result;
    }

    void Fluent()
    {
        List<int> list = new[] { 1, 2, 3 }.ToList();
        IEnumerable<int> sequence = new int[] { 4, 5 }.ToList();
        int[] array = new[] { 6, 7 }.ToArray();
    }
}

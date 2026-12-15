using System.Collections.Concurrent;
using System.Collections.Generic;
using System.Collections.Immutable;
using System.Linq;

public class Sizes
{
    public void Run(List<int> list, int[] array, IList<string> names, ImmutableArray<int> frozen, ConcurrentDictionary<string, int> map)
    {
        var a = list.Count();
        var b = array.Any();
        var c = names.First();
        var d = array.Last();
        var e = frozen.Any();
        var f = map.Count == 0;
        var g = frozen.Length > 0;
        var h = frozen.Count();
    }
}

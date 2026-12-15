using System.Collections.Concurrent;
using System.Collections.Generic;
using System.Collections.Immutable;
using System.Linq;

public class Sizes
{
    public void Run(List<int> list, int[] array, IList<string> names, IEnumerable<int> sequence, ImmutableArray<int> frozen, ConcurrentDictionary<string, int> map)
    {
        var a = list.Count;
        var b = array.Length > 0;
        var c = names[0];
        var d = sequence.Count();
        var e = list.Count(x => x > 1);
        var f = sequence.Any();
        var g = frozen.IsEmpty;
        var h = list.Count == 0;
        var i = sequence.First();
        var j = list.Select(x => x + 1).Count();
        var k = map.Count > 1;
        var l = array.Any(x => x > 1);
    }
}

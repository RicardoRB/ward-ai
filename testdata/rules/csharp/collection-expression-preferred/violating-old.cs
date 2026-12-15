using System;
using System.Collections.Generic;
using System.Linq;

class Lists
{
    private int[] numbers = new[] { 1, 2, 3 };
    private static readonly string[] Names = new string[] { "a", "b" };

    IEnumerable<int> Build(int seed)
    {
        int[] first = new int[] { seed, seed + 1 };
        IEnumerable<int> none = Enumerable.Empty<int>();
        IReadOnlyList<string> text = new[] { "x" };
        int[] empty = Array.Empty<int>();
        return first.Concat(none).Concat(empty);
    }
}

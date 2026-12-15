using System;
using System.Collections.Generic;
using System.Collections.Immutable;

class Fine
{
    private List<string> sized = new List<string>(16);
    private List<string> filled = new List<string> { "a" };
    private IEnumerable<string> loose = new List<string>();
    private List<string> targetTyped = new();
    private int[] numbers = new int[] { 1, 2 };
    private Dictionary<string, int> map = new Dictionary<string, int>();

    void Fill(int[] data, ImmutableArray<int> other)
    {
        Span<int> sized = stackalloc int[4];
        var inferred = stackalloc int[] { 1, 2 };
        ImmutableArray<int> one = ImmutableArray.Create(data);
        ImmutableArray<int> empty = ImmutableArray<int>.Empty;
        ImmutableArray<int> generic = ImmutableArray.Create<int>(1, 2);
        ImmutableArray<int> copy = other;
        List<string> shown = other.Length > 0 ? new List<string>(other.Length) : new List<string>(1);
    }
}

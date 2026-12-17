using System;
using System.Collections.Generic;
using System.Collections.Immutable;

class Buffers
{
    private List<string> names = new List<string>();
    private static readonly HashSet<int> Seen = new HashSet<int>();

    void Fill()
    {
        Span<int> small = stackalloc int[] { 1, 2, 3 };
        ReadOnlySpan<byte> bytes = stackalloc byte[] { 1, 2 };
        ImmutableArray<int> items = ImmutableArray.Create(1, 2, 3);
        ImmutableList<string> words = ImmutableList.Create("a", "b");
    }
}

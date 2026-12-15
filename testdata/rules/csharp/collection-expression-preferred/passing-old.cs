using System;
using System.Collections.Generic;
using System.Linq;

class Lists
{
    private int[] numbers = [1, 2, 3];
    private int[,] grid = new int[,] { { 1, 2 }, { 3, 4 } };

    object Build(int seed)
    {
        var inferred = new[] { 1, 2 };
        object boxed = new int[] { 1 };
        Array loose = new int[] { 1, 2 };
        int[] sized = new int[10];
        int[][] jagged = [[1], [2]];
        IEnumerable<int> view = Enumerable.Range(0, seed);
        List<int> made = new List<int> { 1, 2 };
        var empty = Array.Empty<int>();
        List<int> listed = new int[] { 1 }.ToList();
        return (inferred, boxed, loose, sized, jagged, view, made, empty);
    }
}

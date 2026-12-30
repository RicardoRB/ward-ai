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

using System;
using System.Collections.Generic;

public class Tails
{
    public char Text(string word) => word[word.Length - 1];

    public int Listed(IReadOnlyList<int> values) => values[values.Count - 1];

    public int Spanned(Span<int> window) => window[window.Length - 1];
}

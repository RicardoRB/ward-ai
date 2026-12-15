using System;
using System.Collections.Generic;
using System.IO;

public class Buffers
{
    public int Total()
    {
        IList<int> numbers = new List<int>();
        numbers.Add(1);
        IEnumerable<string> names = new List<string>();
        return numbers.Count + names.GetHashCode();
    }

    public void Release()
    {
        IDisposable stream = new MemoryStream();
        stream.Dispose();
    }
}

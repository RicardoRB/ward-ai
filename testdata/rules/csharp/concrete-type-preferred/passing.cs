using System;
using System.Collections.Generic;
using System.IO;

public class Buffers
{
    public int Concrete()
    {
        List<int> numbers = new List<int>();
        var names = new List<string>();
        return numbers.Count + names.Count;
    }

    public int Reassigned(bool flag)
    {
        IList<int> numbers = new List<int>();
        if (flag)
        {
            numbers = new int[] { 1 };
        }
        return numbers.Count;
    }

    public int FromCall()
    {
        IList<int> numbers = Make();
        return numbers.Count;
    }

    public int ByReference()
    {
        IList<int> numbers = new List<int>();
        Fill(ref numbers);
        return numbers.Count;
    }

    public int Struct()
    {
        IComparable<int> value = 3;
        IComparable boxed = new DateTime();
        return value.CompareTo(1) + boxed.CompareTo(null);
    }

    public int Unrelated()
    {
        object value = new List<int>();
        return value.GetHashCode();
    }

    public int Assigned(bool flag)
    {
        IList<int> numbers;
        numbers = new List<int>();
        return numbers.Count;
    }

    private static IList<int> Make() => new List<int>();

    private static void Fill(ref IList<int> numbers)
    {
        numbers = new List<int>();
    }
}

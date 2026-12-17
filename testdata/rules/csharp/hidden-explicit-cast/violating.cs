using System.Collections.Generic;

class Loops
{
    void Run(List<object> items, object[] array, IEnumerable<object> sequence, HashSet<object> set)
    {
        foreach (string item in items) { }
        foreach (int number in array) { }
        foreach (Loops loop in sequence) { }
        foreach (string[] parts in set) { }
    }
}

public class Bag : System.Collections.IEnumerable
{
    public System.Collections.IEnumerator GetEnumerator() => null;
}

public struct Pair : System.Collections.ICollection
{
    public int Count => 2;
    public bool IsSynchronized => false;
    public object SyncRoot => null;
    public void CopyTo(System.Array array, int index) { }
    public System.Collections.IEnumerator GetEnumerator() => null;
}

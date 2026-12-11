using System.Collections.Generic;
public class A<T, TValue>
{
    public void M<TItem>(List<Key> keys) { }
    void IFoo<Item>.N<TKey>() { }
    // public class B<Key> { }
    private string text = "class B<Key>";
}

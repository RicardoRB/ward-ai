using System.Collections.Generic;

public class Cache
{
    private int size;
    private string name = "cache";
    private List<int> items;

    public Cache(int size)
    {
        this.size = size;
        items = new List<int>();
    }

    public int Size => size;
    public string Name => name;
    public int Count => items.Count;
}

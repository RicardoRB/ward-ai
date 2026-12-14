using System;

public class Calendar
{
    public int this[int row] => 1;

    public int this[long row] => 1;

    public int this[string key] => 1;

    public int this[object key] => 1;

    public int this[Int32 row, System.String key] => 1;

    private int this[DateTime day] => 1;
}

internal class Hidden
{
    public int this[DateTime day] => 1;
}

public class Bag<TKey> : IBag<TKey>
{
    public int this[TKey key] => 1;
}

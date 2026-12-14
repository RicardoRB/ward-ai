using System;

public class Program
{
    private static int counter;

    public static void Main(string[] args)
    {
        counter++;
        Console.WriteLine("hello");
    }
}

public class Other
{
    public void Main(string[] args)
    {
    }
}

public class Wrong
{
    public static void Main(int count)
    {
    }
}

public class Generic
{
    public static void Main<T>()
    {
    }
}

namespace Inner
{
    public class Entry
    {
        public static void Main()
        {
        }
    }
}

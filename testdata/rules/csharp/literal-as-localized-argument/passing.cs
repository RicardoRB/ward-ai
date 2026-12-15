using System;

public class Program
{
    public static void Main(string[] args, string name)
    {
        Console.WriteLine();
        Console.WriteLine("");
        Console.WriteLine("---");
        Console.Write("\n");
        Console.WriteLine("{0}", name);
        Console.WriteLine(Messages.Starting);
        Console.WriteLine(name);
        Console.WriteLine($"Starting {name}");
        Console.Error.WriteLine("Starting the import");
        Log.WriteLine("Starting the import");
        Log.Write("Starting the import");
        Console.WriteLine(1);
        Console.WriteLine('x');
        Console.WriteLine(name, "Starting");
        Console.Beep();
    }
}

public static class Messages
{
    public const string Starting = "Starting the import";
}

public static class Log
{
    public static void WriteLine(string text)
    {
    }

    public static void Write(string text)
    {
    }
}

using System;
using System.IO;
using System.Runtime.ExceptionServices;

public class Handlers
{
    [HandleProcessCorruptedStateExceptions]
    public void Run()
    {
        try
        {
            new FileStream("name", FileMode.Create);
        }
        catch (Exception e)
        {
            Console.WriteLine(e);
        }
    }

    [HandleProcessCorruptedStateExceptions]
    public void Other()
    {
        try
        {
            Run();
        }
        catch
        {
        }
    }
}

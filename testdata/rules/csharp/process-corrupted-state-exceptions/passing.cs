using System;
using System.IO;
using System.Runtime.ExceptionServices;

public class Handlers
{
    [HandleProcessCorruptedStateExceptions]
    public void Rethrown()
    {
        try
        {
            Run();
        }
        catch (Exception e)
        {
            throw;
        }
    }

    [HandleProcessCorruptedStateExceptions]
    public void Specific()
    {
        try
        {
            Run();
        }
        catch (IOException e)
        {
        }
    }

    public void NoAttribute()
    {
        try
        {
            Run();
        }
        catch (Exception e)
        {
        }
    }

    private void Run() { }

    // [HandleProcessCorruptedStateExceptions] void M() { try { } catch { } }
    private string text = "[HandleProcessCorruptedStateExceptions] void M() { try { } catch { } }";
}

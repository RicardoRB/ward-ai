using System;

public class Worker
{
    public void Run()
    {
        try
        {
            Work();
        }
        catch (Exception ex)
        {
            throw ex;
        }
    }

    private void Work() { }

    public void Again()
    {
        try
        {
            Work();
        }
        catch (InvalidOperationException error)
        {
            Log();
            throw error;
        }
    }

    private void Log() { }
}

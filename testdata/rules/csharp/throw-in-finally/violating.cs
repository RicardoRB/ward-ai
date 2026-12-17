using System;

public class Cleanup
{
    public void Run()
    {
        try
        {
            Work();
        }
        finally
        {
            throw new InvalidOperationException("late");
        }
    }

    public void Again(Exception error)
    {
        try
        {
            Work();
        }
        catch (Exception)
        {
        }
        finally
        {
            throw;
        }
    }

    private void Work() { }
}

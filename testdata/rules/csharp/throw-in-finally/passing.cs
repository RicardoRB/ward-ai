using System;

public class Cleanup
{
    public void Run()
    {
        try
        {
            Work();
        }
        catch (Exception)
        {
            throw;
        }
        finally
        {
            Work();
            Action later = () => throw new InvalidOperationException("later");
        }

        throw new InvalidOperationException("after");
    }

    private void Work() { }

    // finally { throw new Exception(); }
    private string text = "finally { throw new Exception(); }";
}

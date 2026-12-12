using System;

public class Worker
{
    public void Run(Exception other)
    {
        try
        {
            Work();
        }
        catch (Exception ex)
        {
            throw;
        }
        catch (InvalidOperationException error)
        {
            throw new ApplicationException("wrapped", error);
        }
        catch
        {
            throw other;
        }
    }

    private void Work() { }

    // catch (Exception ex) { throw ex; }
    private string text = "catch (Exception ex) { throw ex; }";
}

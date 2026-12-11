public class Service
{
    public void Run()
    {
        try
        {
            Work();
        }
        catch (IOException ex)
        {
            Log(ex);
        }

        try
        {
            Work();
        }
        catch (Exception ex)
        {
            Log(ex);
            throw;
        }
    }
}

// catch (Exception ex)
public class Ward1032
{
    public const string InAString = "catch (Exception ex)";
}

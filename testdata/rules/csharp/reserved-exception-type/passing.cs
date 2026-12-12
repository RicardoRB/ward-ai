public class Service
{
    public void Run()
    {
        throw new InvalidOperationException("failed");
    }

    public void Stop()
    {
        throw new CustomException();
    }
}

// throw new Exception("failed");
public class Ward1032
{
    public const string InAString = "throw new Exception(\"failed\");";
}

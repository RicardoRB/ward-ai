public class Service
{
    public void Run()
    {
        throw new Exception("failed");
    }

    public void Stop()
    {
        throw new System.ApplicationException();
    }
}

public class Ward1409
{
    public void Wrapped()
    {
        throw new Exception("outer", new InvalidOperationException("x"));
        throw new Exception("outer", new Exception("inner"));
    }

    public void ThroughVariable()
    {
        var error = new Exception("x");
        throw error;
    }

    private Exception Build() => new Exception("x");

    public void ThroughHelper()
    {
        throw Build();
    }

    public Task NotAnException()
    {
        Log(new Exception("x"));
        var result = new Result(new Exception("x"));
        var numbers = new List<Exception>(new Exception("x"));
        return Task.FromException(new Exception("x"));
    }

    public void InsideACall()
    {
        throw new OrderException("m", Wrap(new Exception("x")));
        throw new OrderException(new Exception("direct"), Wrap(new Exception("nested")));
        throw new OrderException(() => new Exception("x"));
        throw new OrderException("m", cause ?? throw new Exception("x"));
        throw new OrderException("m") { Data2 = new Exception("x") };
        throw new OrderException(new Exception("x").Message);
    }
}

public class Ward1409Exception : Exception
{
    public Ward1409Exception(string name)
        : base(name, Wrap(new Exception("x")))
    {
    }

    // the body builds the same text, which cannot be told from the inner one: both are reported
    public Ward1409Exception()
        : base("m", new Exception("same"))
    {
        throw new Exception("same");
    }
}

public class Ward1409Holder : Holder
{
    public Ward1409Holder()
        : base(new Exception("x"))
    {
    }
}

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

public class InnerCause
{
    public void Positional()
    {
        throw new OrderException("save failed", new Exception("disk full"));
    }

    public void Named()
    {
        throw new OrderException("save failed", innerException: new Exception("disk full"));
    }

    public void Parenthesised()
    {
        throw new OrderException("save failed", (new Exception("disk full")));
    }

    public void Qualified()
    {
        throw new System.InvalidOperationException("save failed", new System.Exception("disk full"));
    }

    public void Generic()
    {
        throw new FaultException<Detail>(new Detail(), new Exception("disk full"));
    }

    public void Aggregate()
    {
        throw new AggregateException(new Exception("first"), new Exception("second"));
    }

    public void ImplicitArray()
    {
        throw new AggregateException(new[] { new Exception("first"), new Exception("second") });
    }

    public void TypedArray()
    {
        throw new AggregateException(new Exception[] { new Exception("first") });
    }

    public void CollectionExpression()
    {
        throw new AggregateException([new Exception("first")]);
    }

    public void ListInitializer()
    {
        throw new AggregateException(new List<Exception> { new Exception("first") });
    }

    public void ListInitializerWithConstructor()
    {
        throw new AggregateException(new List<Exception>() { new Exception("first") });
    }

    public void Fallback(Exception cause)
    {
        throw new OrderException("save failed", cause ?? new Exception("unknown"));
    }

    public void Branch(bool full, Exception cause)
    {
        throw new OrderException("save failed", full ? new Exception("disk full") : cause);
    }

    public void OtherBranch(bool full, Exception cause)
    {
        throw new OrderException("save failed", full ? cause : new Exception("unknown"));
    }

    public OrderException Held()
    {
        var error = new OrderException("save failed", new Exception("disk full"));
        return error;
    }
}

public class StorageException : Exception
{
    public StorageException(string name)
        : base(name, new Exception("storage unavailable"))
    {
    }
}

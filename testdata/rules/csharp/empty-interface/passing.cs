public interface IFull
{
    void Run();
}

public interface IDerived : IFull
{
}

internal interface IHidden
{
}

// public interface IMarker { }
public class Holder
{
    private string text = "public interface IMarker { }";
}

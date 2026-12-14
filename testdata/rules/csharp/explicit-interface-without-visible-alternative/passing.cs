public interface IRunner
{
    void Run();
}

internal interface IHidden
{
    void Hide();
}

public class Visible : IRunner
{
    void IRunner.Run() { }

    public void Run() { }
}

public class Guarded : IRunner
{
    void IRunner.Run() { }

    protected void Run(int times) { }
}

public sealed class Closed : IRunner
{
    void IRunner.Run() { }
}

public class Private : IHidden
{
    void IHidden.Hide() { }
}

internal class NotExposed : IRunner
{
    void IRunner.Run() { }
}

public class Base
{
    public void Run() { }
}

public class Inherits : Base, IRunner
{
    void IRunner.Run() { }
}

public class Disposing : System.IDisposable
{
    void System.IDisposable.Dispose() { }
}

public class Unknown : Library.Base, IRunner
{
    void IRunner.Run() { }
}

public interface IRunner
{
    void Run();
    void Stop();
}

public class Worker : IRunner
{
    void IRunner.Run() { }

    public void Stop() { }
}

public class Outer
{
    public class Inner : IRunner
    {
        void IRunner.Stop() { }

        void IRunner.Run() { }
    }
}

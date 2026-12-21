namespace Shop.Orders;

// The declarations that set the signatures; the files that implement them are not reported again.
public interface IPlanner
{
    void Plan(int a, int b, int c, int d, int e, int f, int g, int h);
}

public abstract class Base
{
    public virtual void Run(int a, int b, int c, int d, int e, int f, int g, int h) { }
}

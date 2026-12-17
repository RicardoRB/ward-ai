using System.Threading.Tasks;

public class Holder
{
    public static int A;

    protected internal int B;

    private protected int C;

    public static new int D;

    public override string ToString() => "";

    public readonly int E = 1;

    public static readonly int F = 1;

    public async Task Run() => await Task.CompletedTask;

    public partial void Split();

    const int G = 1;

    public const int H = 2;

    public virtual void Overridable()
    {
    }

    public abstract class Inner
    {
    }

    internal sealed class Closed
    {
    }
}

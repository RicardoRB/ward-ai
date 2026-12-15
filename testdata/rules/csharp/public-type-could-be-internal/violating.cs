public class Program
{
    public static void Main(string[] args)
    {
    }
}

public interface IRunner
{
}

public enum Mode
{
    Fast,
    Slow,
}

public record Options(int Retries);

public struct Point
{
    public int X;
}

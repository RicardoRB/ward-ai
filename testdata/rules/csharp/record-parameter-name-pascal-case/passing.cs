public record Ok(string Name, int Size);

public class Service(IRepository repository, ILogger logger) : Base(repository)
{
}

public struct Point(int x, int y);

public record Shape(string Name)
{
    public int Scale(int factor) => factor;
}

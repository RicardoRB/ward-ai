using System;

public class Account
{
}

public interface IReader
{
}

public struct Point
{
}

public enum Mode
{
    Fast,
}

public delegate void Callback();

public record Entry(int Id);

namespace Inside
{
    public class Scoped
    {
    }
}

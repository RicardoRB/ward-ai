using System;
using System.Runtime.InteropServices;

public interface IShape
{
    double Area();

    void Draw();

    static abstract IShape Create();
}

[DynamicInterfaceCastableImplementation]
public interface IComplete : IShape
{
    double IShape.Area() => 2;

    void IShape.Draw() { }

    static void Describe() { }

    static int Count => 0;
}

[DynamicInterfaceCastableImplementation]
public interface IWithDefaults : IDisposable
{
    void IDisposable.Dispose() { }
}

// An interface without the attribute is an ordinary interface.
public interface IOrdinary : IShape
{
    void Extra();

    int Size { get; }
}

[DynamicInterfaceCastableImplementation]
public interface IEmpty
{
}

// A base interface the project does not declare cannot be checked.
[DynamicInterfaceCastableImplementation]
public interface IUnknownBase : IUnknownSomewhere
{
    static void Helper() { }
}

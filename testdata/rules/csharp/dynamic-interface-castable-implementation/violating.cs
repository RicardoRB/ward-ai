using System;
using System.Runtime.InteropServices;

public interface IShape
{
    double Area();

    string Name { get; }

    void Draw();
}

public interface IColored : IShape
{
    void Paint(int color);
}

[DynamicInterfaceCastableImplementation]
public interface IRound : IShape
{
    double IShape.Area() => 3.14;
}

[DynamicInterfaceCastableImplementation]
public interface IFlat : IShape
{
    double IShape.Area() => 1;

    string IShape.Name => "flat";

    void Draw() { }

    int Sides { get; }

    event EventHandler Changed;
}

[System.Runtime.InteropServices.DynamicInterfaceCastableImplementationAttribute]
public interface IDisposableShape : IDisposable
{
    void Reset();
}

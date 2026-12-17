public interface IShape { void Draw(); }
public class B : IShape
{
    /// <inheritdoc/>
    public void Draw() { }
}
public class C : B
{
    /// <inheritdoc/>
    public override string ToString() => "";

    /// <inheritdoc cref="B.Draw"/>
    public void Other() { }

    /// <inheritdoc/>
    public new void Hidden() { }
}
public class D
{
    /// <inheritdoc cref="B.Draw"/>
    public void Named() { }

    /// <inheritdoc/>
    public override bool Equals(object other) => false;

    /// <inheritdoc/>
    void IShape.Draw() { }

    // <inheritdoc/>
    public void Ordinary() { }
    private string text = "/// <inheritdoc/>";
}
/// <inheritdoc/>
public partial class Parted { }
/// <inheritdoc/>
public class Derived : B { }

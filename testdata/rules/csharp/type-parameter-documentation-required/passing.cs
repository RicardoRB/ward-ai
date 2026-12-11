/// <summary>Holds.</summary>
/// <typeparam name="T">First.</typeparam>
/// <typeparam name="U">Second.</typeparam>
public class Holder<T, U>
{
    /// <summary>Maps.</summary>
    /// <typeparam name="TIn">Input.</typeparam>
    public void Map<TIn>() { }

    /// <summary>Not generic.</summary>
    public void Plain() { }

    /// <inheritdoc/>
    public void Other<V>() { }

    // <summary>Not documentation.</summary>
    public void Ordinary<W>() { }
    private string text = "/// <summary>x</summary> public void Fake<X>() { }";
}

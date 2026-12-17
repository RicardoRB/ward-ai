using System.Threading.Tasks;
public class A
{
    /// <summary>Counts.</summary>
    /// <returns>The count.</returns>
    public int Count() { return 1; }

    /// <summary>Does nothing.</summary>
    public void Nothing() { }

    /// <summary>Waits.</summary>
    public Task Wait() { return Task.CompletedTask; }

    /// <summary>Inherited.</summary>
    /// <inheritdoc/>
    public int Other() { return 1; }

    /// <summary>A property needs none.</summary>
    public int P { get; set; }

    // <summary>Not documentation.</summary>
    public int Ordinary() { return 1; }
    private string text = "/// <summary>x</summary> public int Fake() { return 1; }";
}

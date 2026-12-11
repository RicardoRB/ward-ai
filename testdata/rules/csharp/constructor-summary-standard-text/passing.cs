public class A
{
    /// <summary>Initializes a new instance of the <see cref="A"/> class.</summary>
    public A() { }

    /// <summary>
    /// Initializes a new instance of the <see cref="A"/> class
    /// with a size.
    /// </summary>
    public A(int a) { }

    /// <summary>Prevents a default instance of the <see cref="A"/> class from being created.</summary>
    private A(string a) { }

    /// <summary>Initializes static members of the <see cref="A"/> class.</summary>
    static A() { }

    /// <summary>A method may say anything.</summary>
    public void Run() { }

    // <summary>Creates a thing.</summary>
    public A(long a) { }
    private string text = "/// <summary>Creates a thing.</summary>";
}

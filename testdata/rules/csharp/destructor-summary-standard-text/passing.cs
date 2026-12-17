public class A
{
    /// <summary>Finalizes an instance of the <see cref="A"/> class.</summary>
    ~A() { }
}
public class B
{
    /// <summary>A method may say anything.</summary>
    public void Run() { }

    // <summary>Cleans up.</summary>
    ~B() { }
    private string text = "/// <summary>Cleans up.</summary>";
}

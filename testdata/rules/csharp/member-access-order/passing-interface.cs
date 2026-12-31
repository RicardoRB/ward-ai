public interface IHandler
{
    void Handle(int value);
    void IOther.Handle(object value) => Handle(1);
}

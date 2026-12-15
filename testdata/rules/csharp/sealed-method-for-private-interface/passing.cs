internal interface IValidator
{
    bool Validate(string user);
}

public interface IOpen
{
    bool Check(string user);
}

public sealed class Sealed : IValidator
{
    public virtual bool Validate(string user) => true;
}

public class NoVirtual : IValidator
{
    public bool Validate(string user) => true;
}

public class Explicit : IValidator
{
    bool IValidator.Validate(string user) => true;
}

public class OnlyInternalConstructor : IValidator
{
    internal OnlyInternalConstructor() { }

    public virtual bool Validate(string user) => true;
}

public class Open : IOpen
{
    public virtual bool Check(string user) => true;
}

public class Other : IValidator
{
    public bool Validate(string user) => true;
    public virtual bool Validate(string user, int extra) => true;
}

internal class Hidden : IValidator
{
    public virtual bool Validate(string user) => true;
}

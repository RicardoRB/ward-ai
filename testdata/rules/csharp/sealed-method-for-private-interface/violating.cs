internal interface IValidator
{
    bool Validate(string user);
}

public class Account : IValidator
{
    public virtual bool Validate(string user)
    {
        return user.Length > 0;
    }
}

public abstract class Base : IValidator
{
    protected Base() { }

    public virtual bool Validate(string user) => true;
}

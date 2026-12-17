public class Base
{
    public Base()
    {
        Init();
        this.Describe();
    }

    protected virtual void Init() { }

    public virtual void Describe() { }
}

public class Derived : Base
{
    public Derived()
    {
        Init();
    }

    protected override void Init() { }
}

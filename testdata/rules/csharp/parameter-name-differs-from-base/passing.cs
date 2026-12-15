public abstract class Shape
{
    public abstract double Scale(double factor, int steps);

    public virtual void Move(int dx, int dy) { }

    public virtual void Move(string name) { }
}

public class Circle : Shape
{
    public override double Scale(double factor, int steps) => factor * steps;

    public override void Move(int dx, int dy) { }

    public override void Move(string name) { }
}

internal class Hidden : Shape
{
    public override double Scale(double ratio, int steps) => 0;
}

public class Named
{
    public override string ToString() => "named";

    public override bool Equals(object other) => false;

    public override int GetHashCode() => 1;
}

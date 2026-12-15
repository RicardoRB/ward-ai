public abstract class Shape
{
    public abstract double Scale(double factor, int steps);

    public virtual void Move(int dx, int dy) { }
}

public class Circle : Shape
{
    public override double Scale(double ratio, int steps) => ratio * steps;

    public override void Move(int offset, int dy) { }
}

public class Ring : Circle
{
    public override void Move(int dx, int distance) { }
}

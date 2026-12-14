namespace Shapes
{
    public class Square
    {
        public int Side;
        private int side;

        public void Draw() { }

        public void Draw(int scale) { }

        public int Area(int width, int height) => width * height;

        protected internal void Resize(int newWidth) { }
    }

    internal class Cube
    {
        public int Edge;
        public int edge;
    }

    public class Cylinder
    {
    }

    internal class CYLINDER
    {
    }
}

public class Calc
{
    public int Twice(int a)
    {
        return a * 2;
    }

    public void Log(string text)
    {
        Write(text);
    }

    private void Write(string text) => System.Console.WriteLine(text);

    public int Run(int a)
    {
        int Inner(int b)
        {
            return b + 1;
        }

        return Inner(a) + Inner(a + 1);
    }
}

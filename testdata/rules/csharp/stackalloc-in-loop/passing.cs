using System;

public class Buffers
{
    public void Run(int n)
    {
        Span<int> a = stackalloc int[4];
        for (int i = 0; i < n; i++)
        {
            a[0] = i;
            Action inner = () =>
            {
                Span<int> c = stackalloc int[2];
            };
        }
    }

    // while (true) { stackalloc int[4]; }
    private string text = "for (;;) { var a = stackalloc int[4]; }";
}

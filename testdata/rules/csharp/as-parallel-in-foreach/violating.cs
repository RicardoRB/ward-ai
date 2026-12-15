using System.Collections.Generic;
using System.Linq;

public class Work
{
    public void Run(List<int> list, int[] array)
    {
        foreach (var item in list.AsParallel())
        {
        }
        foreach (int item in array.AsParallel())
        {
        }
    }
}

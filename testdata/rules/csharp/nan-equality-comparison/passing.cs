public class Numbers
{
    public bool Check(double value, float other)
    {
        if (double.IsNaN(value))
        {
            return true;
        }

        if (value == double.MaxValue)
        {
            return false;
        }

        return other == float.Epsilon;
    }

    // value == double.NaN
    private string text = "value == double.NaN";
}

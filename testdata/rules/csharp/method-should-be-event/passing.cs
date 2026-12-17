public class Widget
{
    public void Fireplace()
    {
    }

    public void Firewall()
    {
    }

    private void RaiseHidden()
    {
    }

    public void Rise()
    {
    }
}

internal class Quiet
{
    public void FireClicked()
    {
    }
}

public class Child : Widget
{
    public override string ToString() => "";
}

public class Listener : IListener
{
    public void FireClicked()
    {
    }
}

namespace Shop.App;

using System.Collections.Generic;

public class Screen
{
    private readonly Renderer _renderer = new();
    private Renderer Painter { get; set; }

    public void Run(Renderer given, bool value)
    {
        Renderer local = new();
        local.Draw("a", true);
        this._renderer.Clear(false);
        new Renderer().Scroll(true);
        Renderer.Beep(loud: true);
        given.Move(true);
        Painter.Paint(true);
        var made = new Renderer();
        made.Zoom(close: true);
    }

    // none of these receivers is known
    public void Unknown(List<Silent> items, dynamic any)
    {
        Make().Trace(true);
        items.ForEach(x => x.Trace(true));
        any.Trace(true);
        var found = Make();
        found.Trace(true);
        Trace(true);
        foreach (var item in items) { item.Flush(true); }
        Silent.Instance.Flush(true);
        var vault = new Vault();
        vault.Seal(true);
    }

    // the name is another type in this member
    public void Other(Printer local)
    {
        local.Flush(true);
    }
}

public partial class Split
{
    public void Merge(string left, bool hard)
    {
        if (hard) { System.Console.WriteLine(left); }
    }

    public void Again()
    {
        Merge(true);
    }
}

public class Twin
{
}

public class Uses
{
    public void Run(Twin twin)
    {
        twin.Sync(true);
    }
}

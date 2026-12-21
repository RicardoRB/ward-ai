using System;

// Remove this class once the migration ends.
class Passing
{
    /* The total is rounded. */
    int total;

    /// <summary>Describes the member.</summary>
    void Run()
    {
        var message = "TODO: not a comment";
        var other = "FIXME";
        var todoList = new[] { "a", "b" };
        total = 1; // a todo list and a fixme-free note
        var autodoc = 2; // MYTODO and TODOS are other words
    }
}

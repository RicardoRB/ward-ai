using System;
using System.IO;
using System.IO.Compression;

public class Unpacker
{
    public void LastName(ZipArchiveEntry entry, string target)
    {
        entry.ExtractToFile(Path.Combine(target, Path.GetFileName(entry.FullName)));
    }

    public void ShortName(ZipArchiveEntry entry, string target)
    {
        entry.ExtractToFile(Path.Combine(target, entry.Name));
    }

    public void Checked(ZipArchiveEntry entry, string target)
    {
        string root = Path.GetFullPath(target) + Path.DirectorySeparatorChar;
        string destination = Path.GetFullPath(Path.Combine(root, entry.FullName));
        if (destination.StartsWith(root, StringComparison.Ordinal))
        {
            entry.ExtractToFile(destination);
        }
    }

    public void NotAnArchive(FileInfo info)
    {
        using var stream = File.Create(info.FullName);
    }

    public void Fixed(ZipArchiveEntry entry)
    {
        Console.WriteLine(entry.FullName);
        entry.ExtractToFile("extracted.bin");
    }

    public void Listed(ZipArchiveEntry entry, string target)
    {
        string path = Path.Combine(target, "report.txt");
        File.Create(path).Dispose();
        string label = entry.FullName;
        Console.WriteLine(label);
    }
}

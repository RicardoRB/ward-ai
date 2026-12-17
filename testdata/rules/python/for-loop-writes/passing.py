output.writelines(lines)
for line in lines:
    output.write(line + "\n")
for line in lines:
    output.write(line)
    output.flush()
for line in lines:
    if line:
        output.write(line)
# for line in lines: output.write(line)
TEXT = "for line in lines: output.write(line)"

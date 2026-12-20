use std::io;

struct Port;

impl Port {
    fn write(&mut self, _bytes: &[u8]) -> io::Result<()> {
        Ok(())
    }

    fn read(&mut self, _bytes: &mut [u8]) -> io::Result<()> {
        Ok(())
    }
}

trait Sink {
    fn write(&mut self, bytes: &[u8]) -> Result<(), String>;
}

impl Sink for Port {
    fn write(&mut self, _bytes: &[u8]) -> Result<(), String> {
        Ok(())
    }
}

fn own(port: &mut Port, sink: &mut dyn Sink) -> io::Result<()> {
    let mut buffer = [0u8; 8];
    port.write(b"x")?;
    port.read(&mut buffer).unwrap();
    sink.write(b"x").unwrap();
    Ok(())
}

fn unresolved(port: &mut serial::Port) -> io::Result<()> {
    port.write(b"x")?;
    Ok(())
}

fn counted(input: &mut impl io::Read, output: &mut impl io::Write) -> io::Result<usize> {
    let mut buffer = [0u8; 8];
    let count = input.read(&mut buffer)?;
    output.write_all(&buffer)?;
    Ok(count)
}

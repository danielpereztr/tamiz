//! csv omite líneas vacías. Hacer explícita la celda vacía conserva su fila
//! en una columna y permite a csv rechazar filas incompletas en varias.
use std::io::{self, Read};

pub(super) struct Records<R> {
    source: R,
    pending: Vec<u8>,
    start: usize,
    quoted: bool,
    previous: u8,
}

impl<R: Read> Records<R> {
    pub fn new(source: R) -> Self {
        Self {
            source,
            pending: Vec::new(),
            start: 0,
            quoted: false,
            previous: b'\n',
        }
    }
}

impl<R: Read> Read for Records<R> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if self.start < self.pending.len() {
            let n = (&self.pending[self.start..]).read(out)?;
            self.start += n;
            return Ok(n);
        }
        let n = self.source.read(out)?;
        self.pending.clear();
        let mut start = 0;
        for (i, &byte) in out[..n].iter().enumerate() {
            if byte == b'"' {
                self.quoted = !self.quoted;
            }
            if !self.quoted
                && matches!(byte, b'\r' | b'\n')
                && matches!(self.previous, b'\r' | b'\n')
                && (self.previous, byte) != (b'\r', b'\n')
            {
                self.pending.extend_from_slice(&out[start..i]);
                self.pending.extend_from_slice(b"\"\"");
                start = i;
            }
            self.previous = byte;
        }
        if !self.pending.is_empty() {
            self.pending.extend_from_slice(&out[start..n]);
            out[..n].copy_from_slice(&self.pending[..n]);
            self.start = n;
        }
        Ok(n)
    }
}

#[test]
fn blank_records() {
    for sep in ["\n", "\r\n", "\r"] {
        let data = ["x", "", "1", "\"\"", "", "2", "", ""].join(sep);
        let mut reader = csv::Reader::from_reader(Records::new(data.as_bytes()));
        let rows: Vec<_> = reader.records().map(|r| r.unwrap()[0].to_owned()).collect();
        assert_eq!(rows, ["", "1", "", "", "2", ""]);
    }
    // Forzar cortes dentro de CRLF, de comillas escapadas y de la salida pendiente.
    let mut reader = Records::new(&b"x\r\n\r\n\n1\n\n"[..]);
    let mut bytes = vec![];
    let mut byte = [0];
    while reader.read(&mut byte).unwrap() > 0 {
        bytes.push(byte[0]);
    }
    assert_eq!(bytes, b"x\r\n\"\"\r\n\"\"\n1\n\"\"\n");
    let mut r = csv::Reader::from_reader(Records::new(&b"\"a\n\nb\",c\n\n"[..]));
    assert_eq!(&r.headers().unwrap()[0], "a\n\nb");
    assert!(r.records().next().unwrap().is_err());
}

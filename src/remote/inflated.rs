use std::io::{self, BufRead, BufReader, Read};

use flate2::{Decompress, FlushDecompress, Status};

const HELD: usize = 32 * 1024;

pub(crate) struct Inflated<R> {
    from: BufReader<R>,
    inflate: Option<Decompress>,
    held: Vec<u8>,
    at: usize,
    ended: bool,
}

impl<R: Read> Inflated<R> {
    pub(super) fn new(from: BufReader<R>, deflated: bool) -> Self {
        let held = if deflated { Vec::with_capacity(HELD) } else { Vec::new() };
        Self { from, inflate: deflated.then(|| Decompress::new(false)), held, at: 0, ended: false }
    }

    pub(crate) fn get_ref(&self) -> &R {
        self.from.get_ref()
    }

    pub(crate) fn buffered(&self) -> bool {
        if self.inflate.is_some() { self.at < self.held.len() } else { !self.from.buffer().is_empty() }
    }

    fn inflate_what_arrived(&mut self) -> io::Result<()> {
        let Some(inflate) = &mut self.inflate else { return Ok(()) };
        self.held.clear();
        self.at = 0;
        let before = inflate.total_in();
        let status = inflate.decompress_vec(self.from.buffer(), &mut self.held, FlushDecompress::None);
        self.ended = status.map_err(io::Error::other)? == Status::StreamEnd;
        let taken = usize::try_from(inflate.total_in() - before).unwrap_or(usize::MAX);
        self.from.consume(taken);
        Ok(())
    }
}

impl<R: Read> Read for Inflated<R> {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        if self.inflate.is_none() {
            return self.from.read(into);
        }
        while !self.buffered() && !self.ended {
            if self.from.fill_buf()?.is_empty() {
                return Ok(0);
            }
            self.inflate_what_arrived()?;
        }
        let read = (&self.held[self.at..]).read(into)?;
        self.at += read;
        if !self.buffered() && !self.ended {
            let _ = self.inflate_what_arrived();
        }
        Ok(read)
    }
}

#[cfg(test)]
mod tests;

//! Reading rows from ACS table-based summary files without downloading
//! them whole.
//!
//! Each file (`acsdt5y2024-c17002.dat`) is pipe-delimited, starts with a
//! header line, and its data lines are sorted by GEO_ID. www2.census.gov
//! serves the files with HTTP range support, so we binary-search for the
//! first line with a given GEO_ID prefix and then read forward only as far
//! as the matching block goes.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;

/// Something that can return byte ranges of one file.
pub trait ByteSource {
    /// Total length in bytes.
    fn len(&mut self) -> Result<u64, String>;
    /// Bytes `[start, end)`, clamped to the file length.
    fn read_range(&mut self, start: u64, end: u64) -> Result<Vec<u8>, String>;
}

/// In-memory file, used by tests.
#[cfg(test)]
pub struct MemSource {
    pub data: Vec<u8>,
    pub reads: usize,
}

#[cfg(test)]
impl MemSource {
    pub fn new(data: impl Into<Vec<u8>>) -> Self {
        MemSource {
            data: data.into(),
            reads: 0,
        }
    }
}

#[cfg(test)]
impl ByteSource for MemSource {
    fn len(&mut self) -> Result<u64, String> {
        Ok(self.data.len() as u64)
    }
    fn read_range(&mut self, start: u64, end: u64) -> Result<Vec<u8>, String> {
        self.reads += 1;
        let n = self.data.len();
        let s = (start as usize).min(n);
        let e = (end as usize).min(n);
        Ok(self.data[s..e].to_vec())
    }
}

/// A summary file downloaded to local disk.
pub struct FileSource {
    path: PathBuf,
    file: File,
}

impl FileSource {
    pub fn open(path: PathBuf) -> Result<Self, String> {
        let file = File::open(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(FileSource { path, file })
    }
}

impl ByteSource for FileSource {
    fn len(&mut self) -> Result<u64, String> {
        self.file
            .metadata()
            .map(|m| m.len())
            .map_err(|e| format!("{}: {e}", self.path.display()))
    }
    fn read_range(&mut self, start: u64, end: u64) -> Result<Vec<u8>, String> {
        let err = |e: std::io::Error| format!("{}: {e}", self.path.display());
        self.file.seek(SeekFrom::Start(start)).map_err(err)?;
        let mut buf = Vec::new();
        (&mut self.file)
            .take(end.saturating_sub(start))
            .read_to_end(&mut buf)
            .map_err(err)?;
        Ok(buf)
    }
}

/// A summary file on a web server that supports HTTP range requests.
pub struct HttpSource {
    agent: ureq::Agent,
    url: String,
    len: Option<u64>,
}

impl HttpSource {
    pub fn new(agent: ureq::Agent, url: String) -> Self {
        HttpSource {
            agent,
            url,
            len: None,
        }
    }

    fn get(&mut self, start: u64, end_inclusive: u64) -> Result<Vec<u8>, String> {
        let resp = self
            .agent
            .get(&self.url)
            .set("Range", &format!("bytes={start}-{end_inclusive}"))
            .call()
            .map_err(|e| match e {
                ureq::Error::Status(404, _) => format!(
                    "{}: not found (is the year right? table-based files exist for 2021 and later)",
                    self.url
                ),
                other => format!("{}: {other}", self.url),
            })?;
        if resp.status() != 206 {
            return Err(format!(
                "{}: server ignored the byte range (status {}); download the file and use --data-dir",
                self.url,
                resp.status()
            ));
        }
        if self.len.is_none()
            && let Some(total) = resp
                .header("Content-Range")
                .and_then(|v| v.rsplit('/').next())
                .and_then(|t| t.trim().parse::<u64>().ok())
        {
            self.len = Some(total);
        }
        let mut buf = Vec::new();
        resp.into_reader()
            .take(end_inclusive - start + 1)
            .read_to_end(&mut buf)
            .map_err(|e| format!("{}: {e}", self.url))?;
        Ok(buf)
    }
}

impl ByteSource for HttpSource {
    fn len(&mut self) -> Result<u64, String> {
        if self.len.is_none() {
            self.get(0, 0)?;
        }
        self.len
            .ok_or_else(|| format!("{}: server did not report the file length", self.url))
    }
    fn read_range(&mut self, start: u64, end: u64) -> Result<Vec<u8>, String> {
        let len = self.len()?;
        let end = end.min(len);
        if start >= end {
            return Ok(Vec::new());
        }
        self.get(start, end - 1)
    }
}

/// Tuning for the search. Larger chunks mean fewer requests.
#[derive(Debug, Clone, Copy)]
pub struct SearchConfig {
    /// Bytes per read when scanning forward.
    pub chunk: u64,
    /// Stop binary searching when the window is this small.
    pub window: u64,
    /// Bytes read per binary-search probe.
    pub probe: u64,
}

impl Default for SearchConfig {
    fn default() -> Self {
        SearchConfig {
            chunk: 256 * 1024,
            window: 256 * 1024,
            probe: 8 * 1024,
        }
    }
}

/// The header line and data lines whose GEO_ID starts with each prefix.
#[derive(Debug, Default)]
pub struct Extract {
    pub header: String,
    pub lines: Vec<String>,
}

fn key_of(line: &[u8]) -> &[u8] {
    let end = line.iter().position(|&b| b == b'|').unwrap_or(line.len());
    &line[..end]
}

/// Read the header line; returns it and the offset where data starts.
fn read_header(src: &mut dyn ByteSource, cfg: &SearchConfig) -> Result<(String, u64), String> {
    let mut buf = Vec::new();
    loop {
        let more = src.read_range(buf.len() as u64, buf.len() as u64 + cfg.probe.max(1))?;
        if more.is_empty() {
            return Err("file has no data lines".into());
        }
        buf.extend_from_slice(&more);
        if let Some(nl) = buf.iter().position(|&b| b == b'\n') {
            let header = String::from_utf8_lossy(&buf[..nl]).trim_end().to_string();
            if !header.starts_with("GEO_ID|") {
                return Err("not an ACS table-based summary file (header lacks GEO_ID)".into());
            }
            return Ok((header, nl as u64 + 1));
        }
    }
}

/// First line start at or after `pos` (pos > data_start), with its key.
fn probe(
    src: &mut dyn ByteSource,
    pos: u64,
    len: u64,
    cfg: &SearchConfig,
) -> Result<Option<(u64, Vec<u8>)>, String> {
    // Read from pos-1 so that a line starting exactly at pos is seen.
    let base = pos - 1;
    let mut buf: Vec<u8> = Vec::new();
    let mut start_in_buf: Option<usize> = None;
    loop {
        let off = base + buf.len() as u64;
        if off >= len {
            break;
        }
        let more = src.read_range(off, off + cfg.probe.max(1))?;
        if more.is_empty() {
            break;
        }
        buf.extend_from_slice(&more);
        if start_in_buf.is_none() {
            start_in_buf = buf.iter().position(|&b| b == b'\n').map(|i| i + 1);
        }
        if let Some(s) = start_in_buf
            && buf[s..].contains(&b'|')
        {
            break;
        }
    }
    match start_in_buf {
        Some(s) if s < buf.len() => {
            let rest = &buf[s..];
            let line_end = rest.iter().position(|&b| b == b'\n').unwrap_or(rest.len());
            Ok(Some((base + s as u64, key_of(&rest[..line_end]).to_vec())))
        }
        _ => Ok(None),
    }
}

/// Find every data line whose GEO_ID starts with one of `prefixes`.
pub fn extract(
    src: &mut dyn ByteSource,
    prefixes: &[String],
    cfg: &SearchConfig,
) -> Result<Extract, String> {
    let (header, data_start) = read_header(src, cfg)?;
    let len = src.len()?;
    let mut lines = Vec::new();
    for prefix in prefixes {
        lines.extend(extract_prefix(
            src,
            prefix.as_bytes(),
            data_start,
            len,
            cfg,
        )?);
    }
    Ok(Extract { header, lines })
}

fn extract_prefix(
    src: &mut dyn ByteSource,
    prefix: &[u8],
    data_start: u64,
    len: u64,
    cfg: &SearchConfig,
) -> Result<Vec<String>, String> {
    // Invariant: `lo` is a line start, and every line before it has a key
    // below `prefix`. `hi` only bounds the work: the first matching line
    // starts at most one line past it.
    let mut lo = data_start;
    let mut hi = len;
    while hi - lo > cfg.window.max(2) {
        let mid = lo + (hi - lo) / 2;
        match probe(src, mid, len, cfg)? {
            Some((s, key)) if key.as_slice() < prefix => lo = s,
            _ => hi = mid,
        }
    }

    // Scan forward from `lo`.
    let mut out = Vec::new();
    let mut pos = lo;
    let mut pending: Vec<u8> = Vec::new();
    let mut last_key: Vec<u8> = Vec::new();
    loop {
        let chunk = if pos < len {
            let c = src.read_range(pos, pos + cfg.chunk.max(1))?;
            pos += c.len() as u64;
            c
        } else {
            Vec::new()
        };
        let eof = chunk.is_empty();
        pending.extend_from_slice(&chunk);
        let mut consumed = 0;
        loop {
            let rest = &pending[consumed..];
            let line = match rest.iter().position(|&b| b == b'\n') {
                Some(nl) => &rest[..nl],
                None if eof && !rest.is_empty() => rest,
                None => break,
            };
            consumed += (line.len() + 1).min(rest.len());
            let line = line.strip_suffix(b"\r").unwrap_or(line);
            if line.is_empty() {
                continue;
            }
            let key = key_of(line);
            if key < last_key.as_slice() {
                return Err(format!(
                    "file is not sorted by GEO_ID near {}; download it and use --data-dir",
                    String::from_utf8_lossy(key)
                ));
            }
            last_key.clear();
            last_key.extend_from_slice(key);
            if key.starts_with(prefix) {
                out.push(String::from_utf8_lossy(line).into_owned());
            } else if key > prefix {
                return Ok(out);
            }
        }
        pending.drain(..consumed);
        if eof {
            return Ok(out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> String {
        let mut s = String::from("GEO_ID|T_E001|T_M001\n");
        s.push_str("0100000US|1000|5\n");
        s.push_str("0400000US17|500|4\n");
        s.push_str("0400000US18|400|3\n");
        for county in ["17031", "17043", "18097"] {
            for t in 0..40 {
                s.push_str(&format!(
                    "1400000US{county}{:06}|{}|{}\n",
                    t * 100,
                    t,
                    t + 1
                ));
            }
        }
        s.push_str("1500000US170310000001|9|9\n");
        s.push_str("860Z200US60601|77|8\n");
        s.push_str("860Z200US99999|1|1");
        s
    }

    fn configs() -> Vec<SearchConfig> {
        vec![
            SearchConfig {
                chunk: 1,
                window: 2,
                probe: 1,
            },
            SearchConfig {
                chunk: 7,
                window: 3,
                probe: 5,
            },
            SearchConfig {
                chunk: 64,
                window: 16,
                probe: 32,
            },
            SearchConfig::default(),
        ]
    }

    #[test]
    fn finds_block_for_prefix_at_all_chunk_sizes() {
        for cfg in configs() {
            let mut src = MemSource::new(sample());
            let ex = extract(&mut src, &["1400000US17043".to_string()], &cfg).unwrap();
            assert_eq!(ex.header, "GEO_ID|T_E001|T_M001");
            assert_eq!(ex.lines.len(), 40, "{cfg:?}");
            assert!(ex.lines[0].starts_with("1400000US17043000000|0|1"));
            assert!(ex.lines[39].starts_with("1400000US17043003900|39|40"));
        }
    }

    #[test]
    fn finds_first_and_last_lines() {
        for cfg in configs() {
            let mut src = MemSource::new(sample());
            let ex = extract(
                &mut src,
                &["0100000US".to_string(), "860Z200US99999".to_string()],
                &cfg,
            )
            .unwrap();
            assert_eq!(
                ex.lines,
                vec!["0100000US|1000|5", "860Z200US99999|1|1"],
                "{cfg:?}"
            );
        }
    }

    #[test]
    fn missing_prefix_gives_nothing() {
        for cfg in configs() {
            let mut src = MemSource::new(sample());
            for p in ["1400000US17044", "0000", "9999", "1400000US18097003901"] {
                let ex = extract(&mut src, &[p.to_string()], &cfg).unwrap();
                assert!(ex.lines.is_empty(), "{p} {cfg:?}");
            }
        }
    }

    #[test]
    fn short_prefix_matches_several_keys() {
        let mut src = MemSource::new(sample());
        let ex = extract(
            &mut src,
            &["0400000US1".to_string()],
            &SearchConfig::default(),
        )
        .unwrap();
        assert_eq!(ex.lines, vec!["0400000US17|500|4", "0400000US18|400|3"]);
    }

    #[test]
    fn reads_far_less_than_whole_file() {
        let mut big = String::from("GEO_ID|T_E001|T_M001\n");
        for i in 0..200_000 {
            big.push_str(&format!("1400000US{:011}|{i}|1\n", i * 7));
        }
        let total = big.len();
        let mut src = MemSource::new(big);
        let cfg = SearchConfig {
            chunk: 4096,
            window: 4096,
            probe: 512,
        };
        let ex = extract(&mut src, &["1400000US00000700".to_string()], &cfg).unwrap();
        // Keys 00000700000..00000700999 that are multiples of 7.
        assert_eq!(
            ex.lines.len(),
            (700_000..701_000).filter(|k| k % 7 == 0).count()
        );
        assert!(src.reads < 60, "reads = {}", src.reads);
        assert!(total > 5_000_000);
    }

    #[test]
    fn rejects_unsorted_and_foreign_files() {
        let mut src = MemSource::new("GEO_ID|A\n1400000US2|1\n1400000US1|2\n");
        let cfg = SearchConfig {
            chunk: 1024,
            window: 1024,
            probe: 64,
        };
        assert!(extract(&mut src, &["1400000US".to_string()], &cfg).is_err());
        let mut src = MemSource::new("name,value\nx,1\n");
        assert!(extract(&mut src, &["1".to_string()], &cfg).is_err());
    }

    #[test]
    fn file_source_reads_ranges() {
        let dir =
            std::env::temp_dir().join(format!("acs-area-profile-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("t.dat");
        std::fs::write(&path, sample()).unwrap();
        let mut src = FileSource::open(path).unwrap();
        let ex = extract(
            &mut src,
            &["860Z200US606".to_string()],
            &SearchConfig::default(),
        )
        .unwrap();
        assert_eq!(ex.lines, vec!["860Z200US60601|77|8"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

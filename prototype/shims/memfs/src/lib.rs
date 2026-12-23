//! In-memory stand-in for the parts of std::fs, tempfile and walkdir that rgb-lib uses.
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

type Data = Arc<Mutex<Vec<u8>>>;
#[derive(Clone)]
enum Node { Dir, File(Data) }
static FS: Mutex<BTreeMap<PathBuf, Node>> = Mutex::new(BTreeMap::new());
static N: AtomicU64 = AtomicU64::new(0);

fn nf(p: &Path) -> io::Error { io::Error::new(io::ErrorKind::NotFound, format!("memfs: {p:?} not found")) }
fn norm(p: &Path) -> PathBuf { p.components().collect() }
fn get(p: &Path) -> io::Result<Node> {
    if p == Path::new("/") { return Ok(Node::Dir); }
    FS.lock().unwrap().get(&norm(p)).cloned().ok_or_else(|| nf(p))
}
fn data(p: &Path) -> io::Result<Data> { match get(p)? { Node::File(d) => Ok(d), Node::Dir => Err(io::Error::other("is a directory")) } }
fn put(p: &Path, n: Node) -> io::Result<()> {
    if let Some(q) = p.parent() { if !matches!(get(q)?, Node::Dir) { return Err(io::Error::other("parent is not a directory")); } }
    FS.lock().unwrap().insert(norm(p), n);
    Ok(())
}
pub fn read(p: impl AsRef<Path>) -> io::Result<Vec<u8>> { Ok(data(p.as_ref())?.lock().unwrap().clone()) }
pub fn read_to_string(p: impl AsRef<Path>) -> io::Result<String> { String::from_utf8(read(p)?).map_err(io::Error::other) }
pub fn write(p: impl AsRef<Path>, b: impl AsRef<[u8]>) -> io::Result<()> { File::create(p)?.write_all(b.as_ref()) }
pub fn create_dir(p: impl AsRef<Path>) -> io::Result<()> {
    if get(p.as_ref()).is_ok() { return Err(io::ErrorKind::AlreadyExists.into()); }
    put(p.as_ref(), Node::Dir)
}
pub fn create_dir_all(p: impl AsRef<Path>) -> io::Result<()> {
    let p = p.as_ref();
    if get(p).is_ok() { return Ok(()); }
    if let Some(q) = p.parent() { create_dir_all(q)?; }
    put(p, Node::Dir)
}
pub fn remove_file(p: impl AsRef<Path>) -> io::Result<()> { data(p.as_ref())?; FS.lock().unwrap().remove(&norm(p.as_ref())); Ok(()) }
pub fn remove_dir_all(p: impl AsRef<Path>) -> io::Result<()> {
    get(p.as_ref())?;
    let p = norm(p.as_ref());
    FS.lock().unwrap().retain(|k, _| !k.starts_with(&p));
    Ok(())
}
pub fn remove_dir(p: impl AsRef<Path>) -> io::Result<()> { FS.lock().unwrap().remove(&norm(p.as_ref())); Ok(()) }
pub fn rename(a: impl AsRef<Path>, b: impl AsRef<Path>) -> io::Result<()> {
    get(a.as_ref())?;
    let (a, b) = (norm(a.as_ref()), norm(b.as_ref()));
    let mut fs = FS.lock().unwrap();
    let moved: Vec<PathBuf> = fs.keys().filter(|k| k.starts_with(&a)).cloned().collect();
    for k in moved {
        let n = fs.remove(&k).unwrap();
        let rest = k.strip_prefix(&a).unwrap();
        fs.insert(if rest.as_os_str().is_empty() { b.clone() } else { b.join(rest) }, n);
    }
    Ok(())
}
pub fn copy(a: impl AsRef<Path>, b: impl AsRef<Path>) -> io::Result<u64> { let d = read(a)?; write(b, &d)?; Ok(d.len() as u64) }
pub fn canonicalize(p: impl AsRef<Path>) -> io::Result<PathBuf> { get(p.as_ref())?; Ok(norm(p.as_ref())) }
#[derive(Clone, Copy)]
pub struct FileType(bool);
impl FileType { pub fn is_dir(&self) -> bool { self.0 } pub fn is_file(&self) -> bool { !self.0 } pub fn is_symlink(&self) -> bool { false } }
#[derive(Clone)]
pub struct Permissions;
impl Permissions { pub fn readonly(&self) -> bool { false } }
pub struct Metadata(FileType, u64);
#[allow(clippy::len_without_is_empty)]
impl Metadata {
    pub fn len(&self) -> u64 { self.1 }
    pub fn is_file(&self) -> bool { self.0.is_file() }
    pub fn is_dir(&self) -> bool { self.0.is_dir() }
    pub fn file_type(&self) -> FileType { self.0 }
    pub fn permissions(&self) -> Permissions { Permissions }
}
pub fn metadata(p: impl AsRef<Path>) -> io::Result<Metadata> {
    Ok(match get(p.as_ref())? { Node::Dir => Metadata(FileType(true), 0), Node::File(d) => Metadata(FileType(false), d.lock().unwrap().len() as u64) })
}
pub fn symlink_metadata(p: impl AsRef<Path>) -> io::Result<Metadata> { metadata(p) }
pub fn set_permissions(_: impl AsRef<Path>, _: Permissions) -> io::Result<()> { Ok(()) }
pub struct DirEntry(PathBuf, bool);
impl DirEntry {
    pub fn path(&self) -> PathBuf { self.0.clone() }
    pub fn file_name(&self) -> OsString { self.0.file_name().unwrap().to_owned() }
    pub fn file_type(&self) -> io::Result<FileType> { Ok(FileType(self.1)) }
    pub fn metadata(&self) -> io::Result<Metadata> { metadata(&self.0) }
}
pub fn read_dir(p: impl AsRef<Path>) -> io::Result<std::vec::IntoIter<io::Result<DirEntry>>> {
    get(p.as_ref())?;
    let p = norm(p.as_ref());
    let v: Vec<_> = FS.lock().unwrap().iter().filter(|(k, _)| k.parent() == Some(&p)).map(|(k, n)| Ok(DirEntry(k.clone(), matches!(n, Node::Dir)))).collect();
    Ok(v.into_iter())
}
/// Every file under `p`, for saving to the browser's storage.
pub fn dump(p: impl AsRef<Path>) -> Vec<(PathBuf, Option<Vec<u8>>)> {
    FS.lock().unwrap().iter().filter(|(k, _)| k.starts_with(p.as_ref())).map(|(k, n)| (k.clone(), match n { Node::Dir => None, Node::File(d) => Some(d.lock().unwrap().clone()) })).collect()
}

#[derive(Debug)]
pub enum TryLockError { WouldBlock, Error(io::Error) }
#[derive(Debug)]
pub struct File { d: Data, pos: u64, append: bool }
impl File {
    pub fn open(p: impl AsRef<Path>) -> io::Result<File> {
        Ok(match get(p.as_ref())? { Node::File(d) => File { d, pos: 0, append: false }, Node::Dir => File { d: Default::default(), pos: 0, append: false } })
    }
    pub fn create(p: impl AsRef<Path>) -> io::Result<File> { OpenOptions::new().write(true).create(true).truncate(true).open(p) }
    pub fn create_new(p: impl AsRef<Path>) -> io::Result<File> {
        if get(p.as_ref()).is_ok() { return Err(io::ErrorKind::AlreadyExists.into()); }
        File::create(p)
    }
    pub fn sync_all(&self) -> io::Result<()> { Ok(()) }
    pub fn sync_data(&self) -> io::Result<()> { Ok(()) }
    pub fn metadata(&self) -> io::Result<Metadata> { Ok(Metadata(FileType(false), self.d.lock().unwrap().len() as u64)) }
    pub fn try_lock(&self) -> Result<(), TryLockError> { Ok(()) }
    pub fn set_permissions(&self, _: Permissions) -> io::Result<()> { Ok(()) }
    pub fn set_len(&self, n: u64) -> io::Result<()> { self.d.lock().unwrap().resize(n as usize, 0); Ok(()) }
}
impl Read for File {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        let d = self.d.lock().unwrap();
        let s = (self.pos as usize).min(d.len());
        let n = b.len().min(d.len() - s);
        b[..n].copy_from_slice(&d[s..s + n]);
        self.pos += n as u64;
        Ok(n)
    }
}
impl Write for File {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        let mut d = self.d.lock().unwrap();
        if self.append { self.pos = d.len() as u64; }
        let s = self.pos as usize;
        if d.len() < s + b.len() { d.resize(s + b.len(), 0); }
        d[s..s + b.len()].copy_from_slice(b);
        self.pos += b.len() as u64;
        Ok(b.len())
    }
    fn flush(&mut self) -> io::Result<()> { Ok(()) }
}
impl Write for &File {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> { self.d.lock().unwrap().extend_from_slice(b); Ok(b.len()) }
    fn flush(&mut self) -> io::Result<()> { Ok(()) }
}
impl Seek for File {
    fn seek(&mut self, s: SeekFrom) -> io::Result<u64> {
        let l = self.d.lock().unwrap().len() as i64;
        let p = match s { SeekFrom::Start(n) => n as i64, SeekFrom::End(n) => l + n, SeekFrom::Current(n) => self.pos as i64 + n };
        if p < 0 { return Err(io::ErrorKind::InvalidInput.into()); }
        self.pos = p as u64;
        Ok(self.pos)
    }
}
impl Read for &File { fn read(&mut self, _: &mut [u8]) -> io::Result<usize> { Err(io::Error::other("memfs: shared read")) } }
#[derive(Default)]
pub struct OpenOptions { create: bool, trunc: bool, append: bool, new: bool }
impl OpenOptions {
    pub fn new() -> Self { Self::default() }
    pub fn read(&mut self, _: bool) -> &mut Self { self }
    pub fn write(&mut self, _: bool) -> &mut Self { self }
    pub fn create(&mut self, v: bool) -> &mut Self { self.create = v; self }
    pub fn create_new(&mut self, v: bool) -> &mut Self { self.new = v; self }
    pub fn truncate(&mut self, v: bool) -> &mut Self { self.trunc = v; self }
    pub fn append(&mut self, v: bool) -> &mut Self { self.append = v; self }
    pub fn open(&self, p: impl AsRef<Path>) -> io::Result<File> {
        let p = p.as_ref();
        let d = match data(p) {
            Ok(_) if self.new => return Err(io::ErrorKind::AlreadyExists.into()),
            Ok(d) => d,
            Err(e) if e.kind() == io::ErrorKind::NotFound && (self.create || self.new) => { let d = Data::default(); put(p, Node::File(d.clone()))?; d }
            Err(e) => return Err(e),
        };
        if self.trunc { d.lock().unwrap().clear(); }
        Ok(File { d, pos: 0, append: self.append })
    }
}
/// `Path::exists` and friends, against this filesystem.
pub trait PathMem {
    fn fexists(&self) -> bool;
    fn ftry_exists(&self) -> io::Result<bool>;
    fn fis_dir(&self) -> bool;
    fn fis_file(&self) -> bool;
}
impl PathMem for Path {
    fn fexists(&self) -> bool { get(self).is_ok() }
    fn ftry_exists(&self) -> io::Result<bool> { Ok(self.fexists()) }
    fn fis_dir(&self) -> bool { matches!(get(self), Ok(Node::Dir)) }
    fn fis_file(&self) -> bool { matches!(get(self), Ok(Node::File(_))) }
}
pub mod tempfile {
    use super::*;
    fn name(dir: &Path) -> PathBuf { dir.join(format!(".tmp{:06}", N.fetch_add(1, Ordering::Relaxed))) }
    fn tmp() -> io::Result<PathBuf> { create_dir_all("/tmp")?; Ok("/tmp".into()) }
    #[derive(Debug)]
    pub struct TempDir(PathBuf);
    impl TempDir { pub fn close(self) -> io::Result<()> { remove_dir_all(&self.0) } pub fn path(&self) -> &Path { &self.0 } }
    impl AsRef<Path> for TempDir { fn as_ref(&self) -> &Path { &self.0 } }
    impl Drop for TempDir { fn drop(&mut self) { let _ = remove_dir_all(&self.0); } }
    pub fn tempdir_in(d: impl AsRef<Path>) -> io::Result<TempDir> { let p = name(d.as_ref()); create_dir(&p)?; Ok(TempDir(p)) }
    pub fn tempdir() -> io::Result<TempDir> { tempdir_in(tmp()?) }
    #[derive(Debug)]
    pub struct NamedTempFile { p: PathBuf, f: File }
    #[derive(Debug)]
    pub struct PersistError { pub error: io::Error }
    impl From<PersistError> for io::Error { fn from(e: PersistError) -> Self { e.error } }
    impl std::fmt::Display for PersistError { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { self.error.fmt(f) } }
    impl NamedTempFile {
        pub fn new() -> io::Result<Self> { Self::new_in(tmp()?) }
        pub fn new_in(d: impl AsRef<Path>) -> io::Result<Self> { let p = name(d.as_ref()); Ok(Self { f: File::create_new(&p)?, p }) }
        pub fn path(&self) -> &Path { &self.p }
        pub fn as_file(&self) -> &File { &self.f }
        pub fn as_file_mut(&mut self) -> &mut File { &mut self.f }
        pub fn persist_noclobber(self, to: impl AsRef<Path>) -> Result<File, PersistError> {
            if get(to.as_ref()).is_ok() { return Err(PersistError { error: io::ErrorKind::AlreadyExists.into() }); }
            self.persist(to)
        }
        pub fn persist(self, to: impl AsRef<Path>) -> Result<File, PersistError> { rename(&self.p, to.as_ref()).and_then(|_| File::open(to)).map_err(|error| PersistError { error }) }
    }
    impl AsRef<Path> for NamedTempFile { fn as_ref(&self) -> &Path { &self.p } }
    impl Drop for NamedTempFile { fn drop(&mut self) { let _ = remove_file(&self.p); } }
    impl Read for NamedTempFile { fn read(&mut self, b: &mut [u8]) -> io::Result<usize> { self.f.read(b) } }
    impl Write for NamedTempFile { fn write(&mut self, b: &[u8]) -> io::Result<usize> { self.f.write(b) } fn flush(&mut self) -> io::Result<()> { Ok(()) } }
    impl Seek for NamedTempFile { fn seek(&mut self, s: SeekFrom) -> io::Result<u64> { self.f.seek(s) } }
}
pub mod walkdir {
    use super::*;
    pub struct WalkDir(PathBuf);
    pub struct Entry(PathBuf);
    impl Entry { pub fn path(&self) -> &Path { &self.0 } }
    pub struct IntoIter(std::vec::IntoIter<PathBuf>);
    impl WalkDir { pub fn new(p: impl AsRef<Path>) -> Self { WalkDir(norm(p.as_ref())) } #[allow(clippy::should_implement_trait)] pub fn into_iter(self) -> IntoIter { IntoIter(dump(&self.0).into_iter().map(|x| x.0).collect::<Vec<_>>().into_iter()) } }
    impl IntoIter { pub fn filter_entry<F: FnMut(&Entry) -> bool>(self, mut f: F) -> std::vec::IntoIter<Result<Entry, io::Error>> { self.0.map(Entry).filter(|e| f(e)).map(Ok).collect::<Vec<_>>().into_iter() } }
}

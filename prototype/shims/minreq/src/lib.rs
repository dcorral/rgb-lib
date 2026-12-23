//! The part of minreq that esplora-client uses, over a synchronous XMLHttpRequest.
use std::collections::HashMap;
#[derive(Debug)]
pub enum Error { IoError(std::io::Error), Other(&'static str), InvalidUtf8InBody(std::str::Utf8Error), SerdeJsonError(serde_json::Error) }
impl std::fmt::Display for Error { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "{self:?}") } }
impl std::error::Error for Error {}
pub struct Proxy;
impl Proxy { pub fn new<S: AsRef<str>>(_: S) -> Result<Self, Error> { Err(Error::Other("no proxy")) } }
#[derive(Debug, Clone)]
pub struct Request { m: &'static str, url: String, h: Vec<(String, String)>, b: Vec<u8> }
pub fn get<T: Into<String>>(u: T) -> Request { Request { m: "GET", url: u.into(), h: vec![], b: vec![] } }
pub fn post<T: Into<String>>(u: T) -> Request { Request { m: "POST", url: u.into(), h: vec![], b: vec![] } }
impl Request {
    pub fn with_proxy(self, _: Proxy) -> Self { self }
    pub fn with_timeout(self, _: u64) -> Self { self }
    pub fn with_header<K: Into<String>, V: Into<String>>(mut self, k: K, v: V) -> Self { self.h.push((k.into(), v.into())); self }
    pub fn with_param<K: Into<String>, V: Into<String>>(mut self, k: K, v: V) -> Self {
        self.url = format!("{}{}{}={}", self.url, if self.url.contains('?') { "&" } else { "?" }, k.into(), v.into()); self }
    pub fn with_body<T: Into<Vec<u8>>>(mut self, b: T) -> Self { self.b = b.into(); self }
    pub fn send(self) -> Result<Response, Error> {
        let (s, body) = xhr::request(self.m, &self.url, &self.h, &self.b).map_err(|e| Error::IoError(std::io::Error::other(e)))?;
        Ok(Response { status_code: s as i32, reason_phrase: String::new(), headers: HashMap::new(), url: self.url, body })
    }
}
#[derive(Clone, Debug)]
pub struct Response { pub status_code: i32, pub reason_phrase: String, pub headers: HashMap<String, String>, pub url: String, body: Vec<u8> }
impl Response {
    pub fn as_str(&self) -> Result<&str, Error> { std::str::from_utf8(&self.body).map_err(Error::InvalidUtf8InBody) }
    pub fn as_bytes(&self) -> &[u8] { &self.body }
    pub fn into_bytes(self) -> Vec<u8> { self.body }
    pub fn json<'a, T: serde::Deserialize<'a>>(&'a self) -> Result<T, Error> { serde_json::from_slice(&self.body).map_err(Error::SerdeJsonError) }
}

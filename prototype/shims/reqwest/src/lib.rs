//! The part of reqwest::blocking that rgb-lib uses, over a synchronous XMLHttpRequest.
pub use http::{StatusCode, header};
pub use url::Url;
#[derive(Debug)]
pub struct Error { m: String, connect: bool }
impl std::fmt::Display for Error { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str(&self.m) } }
impl std::error::Error for Error {}
impl Error {
    pub fn is_connect(&self) -> bool { self.connect }
    pub fn is_timeout(&self) -> bool { false }
    pub fn is_builder(&self) -> bool { false }
    pub fn without_url(self) -> Self { self }
}
pub mod redirect { pub struct Policy; impl Policy { pub fn none() -> Self { Policy } } }
pub mod blocking {
    use super::*;
    use std::time::Duration;
    #[derive(Clone, Debug)]
    pub struct Client;
    pub struct ClientBuilder;
    impl ClientBuilder {
        pub fn connect_timeout(self, _: Duration) -> Self { self }
        pub fn timeout(self, _: Duration) -> Self { self }
        pub fn redirect(self, _: redirect::Policy) -> Self { self }
        pub fn build(self) -> Result<Client, Error> { Ok(Client) }
    }
    impl Client {
        pub fn builder() -> ClientBuilder { ClientBuilder }
        pub fn get(&self, u: impl AsRef<str>) -> RequestBuilder { RequestBuilder { m: "GET", url: u.as_ref().into(), h: vec![], b: vec![] } }
        pub fn post(&self, u: impl AsRef<str>) -> RequestBuilder { RequestBuilder { m: "POST", url: u.as_ref().into(), h: vec![], b: vec![] } }
    }
    pub struct RequestBuilder { m: &'static str, url: String, h: Vec<(String, String)>, b: Vec<u8> }
    impl RequestBuilder {
        fn set(mut self, k: &str, v: &str) -> Self { self.h.retain(|x| !x.0.eq_ignore_ascii_case(k)); self.h.push((k.into(), v.into())); self }
        pub fn header(self, k: header::HeaderName, v: impl AsRef<str>) -> Self { self.set(k.as_str(), v.as_ref()) }
        pub fn bearer_auth(self, t: impl std::fmt::Display) -> Self { self.set("authorization", &format!("Bearer {t}")) }
        pub fn json<T: serde::Serialize + ?Sized>(mut self, b: &T) -> Self { self.b = serde_json::to_vec(b).unwrap(); self.set("content-type", "application/json") }
        pub fn multipart(mut self, f: multipart::Form) -> Self {
            let bd = "----rgblibformboundary7d1";
            for (n, p) in f.0 {
                self.b.extend(format!("--{bd}\r\nContent-Disposition: form-data; name=\"{n}\"").bytes());
                if let Some(x) = p.name { self.b.extend(format!("; filename=\"{x}\"").bytes()); }
                self.b.extend(b"\r\n");
                if let Some(x) = p.mime { self.b.extend(format!("Content-Type: {x}\r\n").bytes()); }
                self.b.extend(b"\r\n"); self.b.extend(p.data); self.b.extend(b"\r\n");
            }
            self.b.extend(format!("--{bd}--\r\n").bytes());
            self.set("content-type", &format!("multipart/form-data; boundary={bd}"))
        }
        pub fn send(self) -> Result<Response, Error> {
            let (s, b) = xhr::request(self.m, &self.url, &self.h, &self.b).map_err(|m| Error { m, connect: false })?;
            Ok(Response { s: StatusCode::from_u16(s).unwrap(), b: std::io::Cursor::new(b) })
        }
    }
    pub struct Response { s: StatusCode, b: std::io::Cursor<Vec<u8>> }
    impl Response {
        pub fn status(&self) -> StatusCode { self.s }
        pub fn json<T: serde::de::DeserializeOwned>(self) -> Result<T, Error> { serde_json::from_slice(self.b.get_ref()).map_err(|e| Error { m: e.to_string(), connect: false }) }
        pub fn text(self) -> Result<String, Error> { Ok(String::from_utf8_lossy(self.b.get_ref()).into()) }
        pub fn bytes(self) -> Result<Vec<u8>, Error> { Ok(self.b.into_inner()) }
    }
    impl std::io::Read for Response { fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> { self.b.read(b) } }
    pub mod multipart {
        use super::Error;
        #[derive(Default)]
        pub struct Form(pub(super) Vec<(String, Part)>);
        pub struct Part { pub(super) data: Vec<u8>, pub(super) name: Option<String>, pub(super) mime: Option<String> }
        impl Form {
            pub fn new() -> Self { Self::default() }
            pub fn text(self, n: impl Into<String>, v: impl Into<String>) -> Self { self.part(n, Part::text(v)) }
            pub fn part(mut self, n: impl Into<String>, p: Part) -> Self { self.0.push((n.into(), p)); self }
        }
        impl Part {
            pub fn text(v: impl Into<String>) -> Self { Part { data: v.into().into_bytes(), name: None, mime: None } }
            pub fn bytes(v: impl Into<Vec<u8>>) -> Self { Part { data: v.into(), name: None, mime: Some("application/octet-stream".into()) } }
            pub fn file(p: impl AsRef<std::path::Path>) -> std::io::Result<Self> {
                Ok(Part { data: memfs::read(p.as_ref())?, name: Some(p.as_ref().file_name().unwrap().to_string_lossy().into()), mime: Some("application/octet-stream".into()) })
            }
            pub fn file_name(mut self, n: impl Into<String>) -> Self { self.name = Some(n.into()); self }
            pub fn mime_str(mut self, m: &str) -> Result<Self, Error> { self.mime = Some(m.into()); Ok(self) }
        }
    }
}

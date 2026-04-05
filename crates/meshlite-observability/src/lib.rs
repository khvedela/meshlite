use std::io::{Read, Write};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{anyhow, Context, Result};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::json;
use url::Url;
use wasmcloud_component::http::{self, HeaderName, HeaderValue, Response, StatusCode};
use wasmcloud_component::wasi;

pub fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or_default()
}

pub fn request_id() -> String {
    format!("req-{}", now_millis())
}

pub fn json_response<T: Serialize>(
    status: StatusCode,
    value: &T,
) -> http::Result<Response<Vec<u8>>> {
    let body = serde_json::to_vec(value)
        .map_err(|err| wasi::http::types::ErrorCode::InternalError(Some(err.to_string())))?;
    let mut response = Response::new(body);
    *response.status_mut() = status;
    response.headers_mut().insert(
        HeaderName::from_static("content-type"),
        HeaderValue::from_static("application/json"),
    );
    Ok(response)
}

pub fn text_response(
    status: StatusCode,
    body: impl Into<String>,
) -> http::Result<Response<Vec<u8>>> {
    let mut response = Response::new(body.into().into_bytes());
    *response.status_mut() = status;
    response.headers_mut().insert(
        HeaderName::from_static("content-type"),
        HeaderValue::from_static("text/plain; charset=utf-8"),
    );
    Ok(response)
}

pub fn read_request_body(request: &mut http::IncomingRequest) -> http::Result<Vec<u8>> {
    let mut body = Vec::new();
    request
        .body_mut()
        .read_to_end(&mut body)
        .map_err(|err| wasi::http::types::ErrorCode::InternalError(Some(err.to_string())))?;
    Ok(body)
}

pub fn parse_json_request<T: serde::de::DeserializeOwned>(
    request: &mut http::IncomingRequest,
) -> http::Result<T> {
    let body = read_request_body(request)?;
    serde_json::from_slice(&body)
        .map_err(|err| wasi::http::types::ErrorCode::InternalError(Some(err.to_string())))
}

pub fn log_event(component: &str, level: &str, payload: serde_json::Value) {
    let record = json!({
        "ts_ms": now_millis(),
        "component": component,
        "level": level,
        "payload": payload,
    });
    println!("{}", record);
}

#[derive(Debug, Clone)]
pub struct ClientResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

pub fn post_json<T: Serialize>(url: &str, body: &T, timeout_ms: u64) -> Result<ClientResponse> {
    let payload = serde_json::to_vec(body)?;
    request(
        "POST",
        url,
        &[("content-type", "application/json")],
        &payload,
        timeout_ms,
    )
}

pub fn get(url: &str, timeout_ms: u64) -> Result<ClientResponse> {
    request("GET", url, &[], &[], timeout_ms)
}

pub fn post_empty(url: &str, timeout_ms: u64) -> Result<ClientResponse> {
    request("POST", url, &[], &[], timeout_ms)
}

pub fn request(
    method: &str,
    url: &str,
    headers: &[(&str, &str)],
    body: &[u8],
    timeout_ms: u64,
) -> Result<ClientResponse> {
    let url = Url::parse(url).with_context(|| format!("invalid URL: {url}"))?;
    let fields = wasi::http::types::Fields::new();
    for (name, value) in headers {
        let name = name.to_string();
        fields
            .append(&name, &value.as_bytes().to_vec())
            .map_err(|err| anyhow!("header append failed: {err:?}"))?;
    }

    let request = wasi::http::types::OutgoingRequest::new(fields);
    request
        .set_method(&method_to_wasi(method))
        .map_err(|_| anyhow!("invalid method"))?;
    request
        .set_scheme(Some(&scheme_to_wasi(url.scheme())))
        .map_err(|_| anyhow!("invalid scheme"))?;
    let authority = match url.port() {
        Some(port) => format!(
            "{}:{port}",
            url.host_str().ok_or_else(|| anyhow!("missing host"))?
        ),
        None => url
            .host_str()
            .ok_or_else(|| anyhow!("missing host"))?
            .to_string(),
    };
    request
        .set_authority(Some(&authority))
        .map_err(|_| anyhow!("invalid authority"))?;
    let path = match url.query() {
        Some(query) => format!("{}?{}", url.path(), query),
        None => url.path().to_string(),
    };
    request
        .set_path_with_query(Some(&path))
        .map_err(|_| anyhow!("invalid path"))?;

    if !body.is_empty() {
        let outgoing = request
            .body()
            .map_err(|_| anyhow!("request body unavailable"))?;
        let mut stream = outgoing
            .write()
            .map_err(|_| anyhow!("request stream unavailable"))?;
        stream.write_all(body)?;
        drop(stream);
        wasi::http::types::OutgoingBody::finish(outgoing, None)
            .map_err(|err| anyhow!("finish outgoing body failed: {err:?}"))?;
    }

    let options = wasi::http::types::RequestOptions::new();
    let _ = options.set_connect_timeout(Some(timeout_ms * 1_000_000));
    let _ = options.set_first_byte_timeout(Some(timeout_ms * 1_000_000));
    let _ = options.set_between_bytes_timeout(Some(timeout_ms * 1_000_000));

    let future = wasi::http::outgoing_handler::handle(request, Some(options))
        .map_err(|err| anyhow!("outgoing request failed: {err:?}"))?;
    let pollable = future.subscribe();
    pollable.block();
    let incoming = future
        .get()
        .ok_or_else(|| anyhow!("response future did not resolve"))?
        .map_err(|_| anyhow!("response already consumed"))?
        .map_err(|err| anyhow!("response error: {err:?}"))?;

    let status = incoming.status();
    let mut header_values = Vec::new();
    for (name, value) in incoming.headers().entries() {
        header_values.push((name, String::from_utf8_lossy(&value).to_string()));
    }
    let body_resource = incoming
        .consume()
        .map_err(|_| anyhow!("cannot consume response body"))?;
    let mut stream = body_resource
        .stream()
        .map_err(|_| anyhow!("cannot read response stream"))?;
    let mut payload = Vec::new();
    stream.read_to_end(&mut payload)?;
    drop(stream);
    let _ = wasi::http::types::IncomingBody::finish(body_resource);

    Ok(ClientResponse {
        status,
        headers: header_values,
        body: payload,
    })
}

pub fn kv_get_json<T: DeserializeOwned>(bucket_name: &str, key: &str) -> Result<Option<T>> {
    let bucket = wasi::keyvalue::store::open(bucket_name)
        .map_err(|err| anyhow!("failed to open KV bucket {bucket_name}: {err:?}"))?;
    let value = bucket
        .get(key)
        .map_err(|err| anyhow!("failed to get KV key {key}: {err:?}"))?;
    match value {
        Some(bytes) => Ok(Some(serde_json::from_slice(&bytes)?)),
        None => Ok(None),
    }
}

pub fn kv_set_json<T: Serialize>(bucket_name: &str, key: &str, value: &T) -> Result<()> {
    let bucket = wasi::keyvalue::store::open(bucket_name)
        .map_err(|err| anyhow!("failed to open KV bucket {bucket_name}: {err:?}"))?;
    let payload = serde_json::to_vec(value)?;
    bucket
        .set(key, &payload)
        .map_err(|err| anyhow!("failed to set KV key {key}: {err:?}"))?;
    Ok(())
}

pub fn kv_delete(bucket_name: &str, key: &str) -> Result<()> {
    let bucket = wasi::keyvalue::store::open(bucket_name)
        .map_err(|err| anyhow!("failed to open KV bucket {bucket_name}: {err:?}"))?;
    bucket
        .delete(key)
        .map_err(|err| anyhow!("failed to delete KV key {key}: {err:?}"))?;
    Ok(())
}

pub fn kv_increment(bucket_name: &str, key: &str, delta: u64) -> Result<u64> {
    let bucket = wasi::keyvalue::store::open(bucket_name)
        .map_err(|err| anyhow!("failed to open KV bucket {bucket_name}: {err:?}"))?;
    wasi::keyvalue::atomics::increment(&bucket, key, delta)
        .map_err(|err| anyhow!("failed to increment KV key {key}: {err:?}"))
}

fn method_to_wasi(method: &str) -> wasi::http::types::Method {
    match method {
        "GET" => wasi::http::types::Method::Get,
        "POST" => wasi::http::types::Method::Post,
        "PUT" => wasi::http::types::Method::Put,
        "DELETE" => wasi::http::types::Method::Delete,
        "PATCH" => wasi::http::types::Method::Patch,
        "OPTIONS" => wasi::http::types::Method::Options,
        other => wasi::http::types::Method::Other(other.to_string()),
    }
}

fn scheme_to_wasi(scheme: &str) -> wasi::http::types::Scheme {
    match scheme {
        "http" => wasi::http::types::Scheme::Http,
        "https" => wasi::http::types::Scheme::Https,
        other => wasi::http::types::Scheme::Other(other.to_string()),
    }
}

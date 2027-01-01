use crate::error::{ApiError, ApiErrorKind, ApiResult};

pub const BASE_URL: &str = "https://diary.e-schools.by";
pub(crate) const MAX_RAW_BODY_BYTES: u64 = 10 * 1024 * 1024;

/// The diary gateway rejects otherwise valid native requests without
/// Accept-Language or a same-origin Referer (HTTP 403 during sign-in).
pub(crate) fn gateway_headers() -> reqwest::header::HeaderMap {
    use reqwest::header::{ACCEPT_LANGUAGE, REFERER, HeaderMap, HeaderValue};
    let mut headers = HeaderMap::new();
    headers.insert(
        ACCEPT_LANGUAGE,
        HeaderValue::from_static("ru-RU,ru;q=0.9,en;q=0.8"),
    );
    headers.insert(
        REFERER,
        HeaderValue::from_static("https://diary.e-schools.by/"),
    );
    headers
}

pub fn validate_and_build_url(path: &str) -> ApiResult<String> {
    if path.starts_with("http://") || path.starts_with("https://") {
        let url = reqwest::Url::parse(path)
            .map_err(|e| ApiError::new(ApiErrorKind::Config, format!("invalid URL: {e}")))?;
        if url.scheme() != "https"
            || url.host_str() != Some("diary.e-schools.by")
            || url.port_or_known_default() != Some(443)
            || !url.username().is_empty()
            || url.password().is_some()
        {
            return Err(ApiError::new(
                ApiErrorKind::Config,
                "authenticated API URL is outside the diary origin",
            ));
        }
        Ok(url.into())
    } else {
        if !path.starts_with('/') || path.starts_with("//") {
            return Err(ApiError::new(
                ApiErrorKind::Config,
                "API path must be root-relative",
            ));
        }
        let url = reqwest::Url::parse(BASE_URL)
            .and_then(|base| base.join(path))
            .map_err(|e| ApiError::new(ApiErrorKind::Config, format!("invalid API path: {e}")))?;
        Ok(url.into())
    }
}

pub fn build_client(token: &str) -> ApiResult<reqwest::blocking::Client> {
    use reqwest::header::{AUTHORIZATION, CONTENT_TYPE, HeaderValue};
    let mut headers = gateway_headers();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
    let authorization = authorization_value(token);
    if !authorization.is_empty()
        && let Ok(value) = HeaderValue::from_str(&authorization)
    {
        headers.insert(AUTHORIZATION, value);
    }
    reqwest::blocking::Client::builder()
        .default_headers(headers)
        .timeout(std::time::Duration::from_secs(15))
        // The default header includes the bearer token. A redirect to a
        // different authority must be surfaced as an API error, never
        // followed with those credentials attached.
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|e| ApiError::new(ApiErrorKind::Config, format!("client build: {e}")))
}

fn authorization_value(token: &str) -> String {
    token.trim().to_string()
}

/// Reads a successful response body as JSON, mapping status/parse failures.
fn decode_json<T: serde::de::DeserializeOwned>(resp: reqwest::blocking::Response) -> ApiResult<T> {
    if !resp.status().is_success() {
        let status = resp.status().as_u16();
        let body = String::from_utf8(read_limited(resp, MAX_RAW_BODY_BYTES)?).map_err(|error| {
            ApiError::new(
                ApiErrorKind::Parse,
                format!("response is not UTF-8: {error}"),
            )
        })?;
        return Err(ApiError::from_status(status, &body));
    }
    let bytes = read_limited(resp, MAX_RAW_BODY_BYTES)?;
    serde_json::from_slice::<T>(&bytes)
        .map_err(|error| ApiError::new(ApiErrorKind::Parse, format!("decode json: {error}")))
}

pub(crate) fn read_limited(reader: impl std::io::Read, limit: u64) -> ApiResult<Vec<u8>> {
    use std::io::Read;

    let mut bytes = Vec::new();
    reader
        .take(limit.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|error| ApiError::new(ApiErrorKind::Network, format!("read body: {error}")))?;
    if bytes.len() as u64 > limit {
        return Err(ApiError::new(
            ApiErrorKind::Parse,
            format!("response body exceeds {limit} bytes"),
        ));
    }
    Ok(bytes)
}

fn read_raw_body(response: reqwest::blocking::Response, limit: u64) -> ApiResult<String> {
    String::from_utf8(read_limited(response, limit)?).map_err(|error| {
        ApiError::new(
            ApiErrorKind::Parse,
            format!("response is not UTF-8: {error}"),
        )
    })
}

pub fn api_get<T: serde::de::DeserializeOwned>(
    client: &reqwest::blocking::Client,
    path: &str,
) -> ApiResult<T> {
    let url = validate_and_build_url(path)?;
    let resp = client
        .get(&url)
        .send()
        .map_err(|e| ApiError::from_reqwest("GET request", &e))?;
    decode_json(resp)
}

pub fn api_get_raw(client: &reqwest::blocking::Client, path: &str) -> ApiResult<String> {
    let url = validate_and_build_url(path)?;
    let resp = client
        .get(&url)
        .send()
        .map_err(|e| ApiError::from_reqwest("GET request", &e))?;

    if !resp.status().is_success() {
        let status = resp.status().as_u16();
        let body = read_raw_body(resp, MAX_RAW_BODY_BYTES)?;
        return Err(ApiError::from_status(status, &body));
    }

    read_raw_body(resp, MAX_RAW_BODY_BYTES)
}

pub fn api_post<T: serde::de::DeserializeOwned>(
    client: &reqwest::blocking::Client,
    path: &str,
    body: &serde_json::Value,
) -> ApiResult<T> {
    let url = validate_and_build_url(path)?;
    let resp = client
        .post(&url)
        .json(body)
        .send()
        .map_err(|e| ApiError::from_reqwest("POST request", &e))?;
    decode_json(resp)
}

pub fn get_user_me(client: &reqwest::blocking::Client) -> ApiResult<crate::entities::UserInfo> {
    api_get(client, super::endpoints::AUTH_ME)
}

pub fn get_student_classes(
    client: &reqwest::blocking::Client,
    school_id: &str,
    student_id: &str,
    from: &str,
    to: &str,
) -> ApiResult<crate::entities::ClassesByDate> {
    let path = super::endpoints::classes(school_id, student_id);
    let body = serde_json::json!({
        "from": from,
        "to": to,
    });
    api_post(client, &path, &body)
}

pub fn get_school_by_id(
    client: &reqwest::blocking::Client,
    school_id: &str,
) -> ApiResult<Option<crate::entities::InstitutionSchool>> {
    let path = super::endpoints::school_by_id(school_id);
    let list: Vec<crate::entities::InstitutionSchool> = api_get(client, &path)?;
    Ok(list.into_iter().next())
}

pub fn get_parent_details(
    client: &reqwest::blocking::Client,
    parent_uuid: &str,
) -> ApiResult<crate::entities::ParentInfo> {
    let path = super::endpoints::parent_details(parent_uuid);
    api_get(client, &path)
}

pub fn get_child_representative(
    client: &reqwest::blocking::Client,
    parent_uuid: &str,
) -> ApiResult<crate::entities::ChildRepresentative> {
    let path = super::endpoints::child_representative(parent_uuid);
    api_get(client, &path)
}

/// Sends a password-change PUT and maps server-side field errors.
///
/// The school service answers with `details: [{ value: "..." }]` for rejected
/// passwords; that text is a validation message, so it is preserved verbatim
/// instead of being replaced by an HTTP status.
fn put_password(
    client: &reqwest::blocking::Client,
    path: &str,
    old_password: &str,
    new_password: &str,
) -> ApiResult<()> {
    let body = serde_json::json!({
        "old_password": old_password,
        "new_password": new_password,
    });
    let url = validate_and_build_url(path)?;
    let resp = client
        .put(&url)
        .json(&body)
        .send()
        .map_err(|e| ApiError::from_reqwest("PUT password", &e))?;

    if !resp.status().is_success() {
        let status = resp.status().as_u16();
        let body_text = read_raw_body(resp, MAX_RAW_BODY_BYTES)?;
        if let Ok(err_val) = serde_json::from_str::<serde_json::Value>(&body_text)
            && let Some(details) = err_val.get("details").and_then(|value| value.as_array())
            && let Some(value) = details
                .first()
                .and_then(|detail| detail.get("value"))
                .and_then(serde_json::Value::as_str)
        {
            let kind = match status {
                401 => ApiErrorKind::Unauthorized,
                403 => ApiErrorKind::Forbidden,
                _ => ApiErrorKind::UnexpectedResponse,
            };
            return Err(ApiError::new(kind, value.to_string()));
        }
        return Err(ApiError::from_status(status, &body_text));
    }
    Ok(())
}

pub fn change_parent_temp_password(
    client: &reqwest::blocking::Client,
    parent_uuid: &str,
    old_password: &str,
    new_password: &str,
) -> ApiResult<()> {
    put_password(
        client,
        &super::endpoints::change_temp_password(parent_uuid),
        old_password,
        new_password,
    )
}

pub fn change_parent_password(
    client: &reqwest::blocking::Client,
    parent_uuid: &str,
    old_password: &str,
    new_password: &str,
) -> ApiResult<()> {
    put_password(
        client,
        &super::endpoints::change_password(parent_uuid),
        old_password,
        new_password,
    )
}

#[cfg(test)]
mod auth_header_tests {
    use super::{
        authorization_value, build_client, gateway_headers, read_limited, validate_and_build_url,
    };

    #[test]
    fn gateway_headers_are_valid() {
        use reqwest::header::{ACCEPT_LANGUAGE, REFERER};

        assert_eq!(
            gateway_headers().get(ACCEPT_LANGUAGE).unwrap(),
            "ru-RU,ru;q=0.9,en;q=0.8"
        );
        assert_eq!(
            gateway_headers().get(REFERER).unwrap(),
            "https://diary.e-schools.by/"
        );
    }

    #[test]
    fn access_tokens_are_sent_in_the_format_returned_by_the_api() {
        assert_eq!(authorization_value("abc.def.ghi"), "abc.def.ghi");
        assert_eq!(
            authorization_value("Bearer abc.def.ghi"),
            "Bearer abc.def.ghi"
        );
        assert_eq!(authorization_value("Token opaque"), "Token opaque");
    }

    #[test]
    fn authenticated_urls_are_confined_to_the_exact_diary_origin() {
        assert!(validate_and_build_url("/api/me").is_ok());
        assert!(validate_and_build_url("https://diary.e-schools.by/api/me").is_ok());
        for unsafe_url in [
            "http://diary.e-schools.by/api/me",
            "https://oauth.rios.unibel.by/api/me",
            "https://diary.e-schools.by.evil.test/api/me",
            "https://diary.e-schools.by@evil.test/api/me",
            "https://diary.e-schools.by:444/api/me",
            "//evil.test/api/me",
            "api/me",
        ] {
            assert!(validate_and_build_url(unsafe_url).is_err(), "{unsafe_url}");
        }
    }

    #[test]
    fn raw_body_reader_rejects_oversized_payloads() {
        use std::io::Cursor;

        assert_eq!(read_limited(Cursor::new(b"ok"), 2).unwrap(), b"ok");
        let error = read_limited(Cursor::new(b"too large"), 2).expect_err("body must be bounded");
        assert_eq!(error.kind(), crate::error::ApiErrorKind::Parse);
    }

    #[test]
    fn encoded_path_segments_survive_url_validation() {
        let path = crate::client::endpoints::parent_details("parent/id");
        let url = validate_and_build_url(&path).expect("encoded path should be valid");
        assert!(url.ends_with("/parents/parent%2Fid"), "{url}");
    }

    #[test]
    fn authenticated_client_does_not_follow_redirects() {
        use std::io::{Read, Write};
        use std::net::TcpListener;
        use std::sync::mpsc;
        use std::time::{Duration, Instant};

        let listener = match TcpListener::bind("127.0.0.1:0") {
            Ok(listener) => listener,
            // The restricted local test sandbox deliberately forbids binding
            // sockets. CI and normal developer hosts run the regression.
            Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => return,
            Err(error) => panic!("local listener: {error}"),
        };
        let address = listener.local_addr().expect("listener address");
        let (count_tx, count_rx) = mpsc::channel();
        std::thread::spawn(move || {
            let (mut first, _) = listener.accept().expect("first request");
            let mut request = [0u8; 1024];
            let _ = first.read(&mut request);
            write!(
                first,
                "HTTP/1.1 302 Found\r\nLocation: http://{address}/second\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            )
            .expect("redirect response");
            drop(first);

            listener
                .set_nonblocking(true)
                .expect("nonblocking listener");
            let deadline = Instant::now() + Duration::from_millis(200);
            let mut requests = 1;
            while Instant::now() < deadline {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        requests += 1;
                        let _ = stream.read(&mut request);
                        let _ = stream.write_all(
                            b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                        );
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(2));
                    }
                    Err(error) => panic!("accept redirect request: {error}"),
                }
            }
            let _ = count_tx.send(requests);
        });

        let response = build_client("test-access-token")
            .expect("client")
            .get(format!("http://{address}/first"))
            .send()
            .expect("first response");
        assert_eq!(response.status(), reqwest::StatusCode::FOUND);
        assert_eq!(
            count_rx.recv_timeout(Duration::from_secs(2)).ok(),
            Some(1),
            "a redirect would replay the authenticated request"
        );
    }
}

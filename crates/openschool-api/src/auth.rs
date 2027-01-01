use serde::{Deserialize, Serialize};

use crate::client::blocking;
use crate::client::endpoints;
use crate::error::{ApiError, ApiErrorKind, ApiResult, preview};

mod parser;
mod token;
use parser::{
    decode_entities, extract_csrf, extract_login_error, extract_meta_refresh, extract_origin,
    extract_return_url, extract_uuid, validate_https_origin,
};
pub use token::{
    PasswordValidationError, extract_token_exp, extract_token_usi, validate_parent_password,
};

const UA: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Mobile/15E148 Safari/604.1";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Token {
    pub access_token: String,
    pub refresh_token: String,
}

#[derive(Debug, Clone)]
pub enum ParentLoginResult {
    Success(Token),
    RequiresNewPassword {
        token: Token,
        parent_uuid: String,
        temp_password: Option<String>,
    },
}

#[derive(Debug, Serialize, Deserialize)]
struct AuthResponse {
    #[serde(alias = "access_token")]
    pub auth_token: String,
    #[serde(default)]
    pub refresh_token: String,
}

fn token_from_response(data: AuthResponse, context: &str) -> ApiResult<Token> {
    if data.auth_token.trim().is_empty() {
        return Err(ApiError::new(
            ApiErrorKind::Parse,
            format!("{context}: response carried no access token"),
        ));
    }
    Ok(Token {
        access_token: data.auth_token,
        refresh_token: data.refresh_token,
    })
}

fn read_auth_body(resp: reqwest::blocking::Response, context: &str) -> ApiResult<String> {
    let bytes = blocking::read_limited(resp, blocking::MAX_RAW_BODY_BYTES)
        .map_err(|error| ApiError::new(error.kind(), format!("{context}: {error}")))?;
    String::from_utf8(bytes)
        .map_err(|error| ApiError::new(ApiErrorKind::Parse, format!("{context}: {error}")))
}

fn decode_auth_json<T: serde::de::DeserializeOwned>(
    resp: reqwest::blocking::Response,
    context: &str,
) -> ApiResult<T> {
    let status = resp.status();
    let body = read_auth_body(resp, context)?;
    if !status.is_success() {
        let error = ApiError::from_status(status.as_u16(), &body);
        return Err(ApiError::new(
            error.kind(),
            format!("{context}: {}", error.detail()),
        ));
    }
    serde_json::from_str(&body)
        .map_err(|error| {
            ApiError::new(
                ApiErrorKind::Parse,
                format!("{context}: {error}; body: {}", preview(&body, 240)),
            )
        })
}

pub struct Auth;

impl Auth {
    pub fn new() -> Self {
        Self
    }

    pub fn login_student_blocking(&self, username: &str, password: &str) -> ApiResult<Token> {
        let client = reqwest::blocking::Client::builder()
            .default_headers(blocking::gateway_headers())
            .cookie_store(true)
            .redirect(reqwest::redirect::Policy::none())
            .user_agent(UA)
            .timeout(std::time::Duration::from_secs(15))
            .build()
            .map_err(|e| ApiError::new(ApiErrorKind::Config, format!("client build: {e}")))?;

        let student_login_url = blocking::validate_and_build_url(endpoints::LOGIN_STUDENT)?;
        let resp1 = client
            .get(student_login_url)
            .send()
            .map_err(|e| ApiError::from_reqwest("login step 1", &e))?;
        let oauth_login_url = resp1
            .headers()
            .get("location")
            .and_then(|v| v.to_str().ok())
            .ok_or_else(|| {
                ApiError::new(
                    ApiErrorKind::UnexpectedResponse,
                    format!("login step 1: no redirect (HTTP {})", resp1.status()),
                )
            })?
            .to_string();

        let login_page_url = if oauth_login_url.starts_with("http") {
            oauth_login_url
        } else {
            format!("{}{}", endpoints::OAUTH_URL, oauth_login_url)
        };
        validate_https_origin(&login_page_url, "oauth.rios.unibel.by")?;
        let resp2 = client
            .get(&login_page_url)
            .send()
            .map_err(|e| ApiError::from_reqwest("login step 2", &e))?;
        let login_html = read_auth_body(resp2, "login step 2 body")?;

        let csrf = extract_csrf(&login_html).ok_or_else(|| {
            ApiError::new(
                ApiErrorKind::UnexpectedResponse,
                "login step 2: no CSRF token on the sign-in page",
            )
        })?;
        let return_url = extract_return_url(&login_html).ok_or_else(|| {
            ApiError::new(
                ApiErrorKind::UnexpectedResponse,
                "login step 2: no ReturnUrl on the sign-in page",
            )
        })?;

        let oauth_origin = extract_origin(&login_page_url);
        let params = [
            ("Input.ReturnUrl", return_url.as_str()),
            ("Input.Username", username),
            ("Input.Password", password),
            ("Input.Button", "login"),
            ("Input.RememberLogin", "false"),
            ("__RequestVerificationToken", csrf.as_str()),
        ];

        let resp3 = client
            .post(format!("{}/Account/Login", oauth_origin))
            .header("Content-Type", "application/x-www-form-urlencoded")
            // The OAuth form is submitted from its own login page. Its
            // anti-forgery policy may reject a bare native POST even when
            // the CSRF field and cookie are valid.
            .header("Origin", &oauth_origin)
            .header("Referer", &login_page_url)
            .form(&params)
            .send()
            .map_err(|e| ApiError::from_reqwest("login step 3", &e))?;

        let callback_raw = match resp3
            .headers()
            .get("location")
            .and_then(|v| v.to_str().ok())
        {
            Some(loc) => loc.to_string(),
            None => {
                let status = resp3.status();
                let body = read_auth_body(resp3, "login step 3 body")?;
                if let Some(err) = extract_login_error(&body) {
                    // The school re-rendered the form with its own message:
                    // credentials were rejected.
                    return Err(ApiError::new(ApiErrorKind::InvalidCredentials, err));
                }
                match extract_meta_refresh(&body) {
                    Some(next) => next,
                    None => {
                        // No redirect, no error banner, no meta refresh. A
                        // re-rendered form still means rejected credentials;
                        // anything else (proxy page, maintenance page, changed
                        // markup) is an unexpected response, not a bad password.
                        if extract_csrf(&body).is_some() || body.contains("Input.Password") {
                            return Err(ApiError::new(
                                ApiErrorKind::InvalidCredentials,
                                "login step 3: credentials rejected",
                            ));
                        }
                        return Err(ApiError::new(
                            ApiErrorKind::UnexpectedResponse,
                            format!(
                                "login step 3: no redirect (HTTP {}): {}",
                                status,
                                preview(&body, 200)
                            ),
                        ));
                    }
                }
            }
        };
        let callback_url = decode_entities(&callback_raw);

        let resp4_url = if callback_url.starts_with("http") {
            callback_url
        } else {
            format!("{}{}", oauth_origin, callback_url)
        };
        validate_https_origin(&resp4_url, "oauth.rios.unibel.by")?;
        let resp4 = client
            .get(&resp4_url)
            .header("Referer", &login_page_url)
            .send()
            .map_err(|e| ApiError::from_reqwest("login step 4", &e))?;

        let diary_callback_raw = match resp4
            .headers()
            .get("location")
            .and_then(|v| v.to_str().ok())
        {
            Some(loc) => loc.to_string(),
            None => {
                let status = resp4.status();
                let body = read_auth_body(resp4, "login step 4 body")?;
                match extract_meta_refresh(&body) {
                    Some(next) => next,
                    None => {
                        return Err(ApiError::new(
                            ApiErrorKind::UnexpectedResponse,
                            format!(
                                "login step 4: no redirect (HTTP {}): {}",
                                status,
                                preview(&body, 200)
                            ),
                        ));
                    }
                }
            }
        };
        let diary_callback_url = decode_entities(&diary_callback_raw);

        let resp5_url = if diary_callback_url.starts_with("http") {
            diary_callback_url
        } else {
            format!("{}{}", blocking::BASE_URL, diary_callback_url)
        };
        validate_https_origin(&resp5_url, "diary.e-schools.by")?;
        let resp5 = client
            .get(&resp5_url)
            .send()
            .map_err(|e| ApiError::from_reqwest("login step 5", &e))?;

        let preauth_redirect_raw = match resp5
            .headers()
            .get("location")
            .and_then(|v| v.to_str().ok())
        {
            Some(loc) => loc.to_string(),
            None => {
                let status = resp5.status();
                let body = read_auth_body(resp5, "login step 5 body")?;
                match extract_meta_refresh(&body) {
                    Some(next) => next,
                    None => {
                        return Err(ApiError::new(
                            ApiErrorKind::UnexpectedResponse,
                            format!(
                                "login step 5: no redirect (HTTP {}): {}",
                                status,
                                preview(&body, 200)
                            ),
                        ));
                    }
                }
            }
        };
        let preauth_redirect = decode_entities(&preauth_redirect_raw);
        let uuid = extract_uuid(&preauth_redirect).ok_or_else(|| {
            ApiError::new(
                ApiErrorKind::UnexpectedResponse,
                "login step 5: no UUID in the preauthorized redirect",
            )
        })?;

        let data_url = blocking::validate_and_build_url(&endpoints::data_for_login(&uuid))?;
        let resp6 = client
            .get(data_url)
            .header("Accept", "application/json")
            .header("Referer", "https://diary.e-schools.by/")
            .send()
            .map_err(|e| ApiError::from_reqwest("login step 6", &e))?;
        let login_data: serde_json::Value = decode_auth_json(resp6, "login step 6 json")?;

        let profile_id = login_data["profile_id"]
            .as_str()
            .map(|s| s.to_string())
            .or_else(|| login_data["profile_id"].as_i64().map(|n| n.to_string()))
            .ok_or_else(|| {
                ApiError::new(
                    ApiErrorKind::Parse,
                    "login step 6: profile_id missing in the school response",
                )
            })?;
        let school_id = login_data["schools"]
            .as_array()
            .and_then(|s| s.first())
            .and_then(|s| s.get("id"))
            .and_then(|id| {
                id.as_str()
                    .map(|s| s.to_string())
                    .or_else(|| id.as_i64().map(|n| n.to_string()))
            })
            .ok_or_else(|| {
                ApiError::new(
                    ApiErrorKind::Parse,
                    "login step 6: school_id missing in the school response",
                )
            })?;
        let kind = login_data["kinds"]
            .as_array()
            .and_then(|k| k.first())
            .and_then(|k| k.as_str())
            .unwrap_or("student")
            .to_lowercase();

        use base64::Engine;
        let token_payload = format!("{}:{}:{}", profile_id, school_id, kind);
        let token_b64 = base64::engine::general_purpose::STANDARD.encode(token_payload.as_bytes());
        let auth_login_url = blocking::validate_and_build_url(&endpoints::auth_login(&token_b64))?;
        let resp7 = client
            .get(auth_login_url)
            .send()
            .map_err(|e| ApiError::from_reqwest("login step 7", &e))?;

        let auth_data: AuthResponse = decode_auth_json(resp7, "login step 7 tokens")?;

        token_from_response(auth_data, "login step 7 tokens")
    }

    pub fn login_parent_blocking(&self, username: &str, password: &str) -> ApiResult<Token> {
        let client = reqwest::blocking::Client::builder()
            .default_headers(blocking::gateway_headers())
            .timeout(std::time::Duration::from_secs(15))
            .user_agent(UA)
            // Credentials must never be replayed to a location supplied by a
            // redirect response. The parent endpoint is expected to return
            // JSON directly; a redirect is an unexpected response.
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|e| ApiError::new(ApiErrorKind::Config, format!("client build: {e}")))?;

        let url = blocking::validate_and_build_url(endpoints::LOGIN_PARENT)?;
        let body = serde_json::json!({
            "login": username,
            "password": password
        });

        let resp = client
            .post(&url)
            .header("Content-Type", "application/json")
            .json(&body)
            .send()
            .map_err(|e| ApiError::from_reqwest("parent login", &e))?;

        let status = resp.status();
        if !status.is_success() {
            let status = status.as_u16();
            let body_text = read_auth_body(resp, "parent login body")?;
            // The API answers with a human-readable field error; keep it as the
            // detail, but classify by status so the UI stays language-independent.
            let server_message = serde_json::from_str::<serde_json::Value>(&body_text)
                .ok()
                .and_then(|val| {
                    val.get("detail")
                        .and_then(|v| v.as_str())
                        .or_else(|| val.get("message").and_then(|v| v.as_str()))
                        .or_else(|| {
                            val.get("non_field_errors")
                                .and_then(|v| v.as_array())
                                .and_then(|arr| arr.first())
                                .and_then(|v| v.as_str())
                        })
                        .map(str::to_string)
                });
            return match server_message {
                Some(message) => {
                    let kind = match status {
                        403 => ApiErrorKind::Forbidden,
                        _ => ApiErrorKind::InvalidCredentials,
                    };
                    Err(ApiError::new(kind, message))
                }
                None => Err(ApiError::from_status(status, &body_text)),
            };
        }

        let auth_data: AuthResponse = decode_auth_json(resp, "parent login json")?;

        token_from_response(auth_data, "parent login json")
    }

    pub fn login_parent_with_status_blocking(
        &self,
        username: &str,
        password: &str,
    ) -> ApiResult<ParentLoginResult> {
        let token = self.login_parent_blocking(username, password)?;
        if let Some(parent_uuid) = extract_token_usi(&token.access_token) {
            let client = blocking::build_client(&token.access_token)?;
            if let Ok(info) = blocking::get_parent_details(&client, &parent_uuid)
                && info.is_temp_password == Some(true)
            {
                return Ok(ParentLoginResult::RequiresNewPassword {
                    token,
                    parent_uuid,
                    temp_password: info.temp_password.or_else(|| Some(password.to_string())),
                });
            }
        }
        Ok(ParentLoginResult::Success(token))
    }

    pub fn login_auto_blocking(&self, username: &str, password: &str) -> ApiResult<Token> {
        let is_all_digits = !username.is_empty() && username.chars().all(|c| c.is_ascii_digit());
        if is_all_digits {
            match self.login_parent_blocking(username, password) {
                Ok(token) => return Ok(token),
                Err(err) => {
                    if let Ok(token) = self.login_student_blocking(username, password) {
                        return Ok(token);
                    }
                    return Err(err);
                }
            }
        }

        match self.login_student_blocking(username, password) {
            Ok(token) => Ok(token),
            Err(student_err) => match self.login_parent_blocking(username, password) {
                Ok(token) => Ok(token),
                Err(_) => Err(student_err),
            },
        }
    }

    pub fn login_blocking(&self, username: &str, password: &str) -> ApiResult<Token> {
        self.login_auto_blocking(username, password)
    }
}

impl Default for Auth {
    fn default() -> Self {
        Self::new()
    }
}

pub fn refresh_access_token(refresh_token: &str) -> ApiResult<(String, String)> {
    let client = reqwest::blocking::Client::builder()
        .default_headers(blocking::gateway_headers())
        .timeout(std::time::Duration::from_secs(15))
        // A refresh token is a credential too. Do not follow an arbitrary
        // redirect while this request body is in flight.
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|e| ApiError::new(ApiErrorKind::Config, format!("client build: {e}")))?;

    let url = blocking::validate_and_build_url(endpoints::AUTH_REFRESH)?;
    let resp = client
        .put(&url)
        .header("Content-Type", "text/plain")
        .body(refresh_token.to_string())
        .send()
        .map_err(|e| ApiError::from_reqwest("token refresh", &e))?;

    let status = resp.status();
    if !status.is_success() {
        let status = status.as_u16();
        let body = read_auth_body(resp, "token refresh body")?;
        return Err(ApiError::from_status(status, &body));
    }

    let data: AuthResponse = decode_auth_json(resp, "refresh json")?;

    if data.auth_token.trim().is_empty() {
        return Err(ApiError::new(
            ApiErrorKind::Parse,
            "refresh response carried no access token",
        ));
    }
    let next_refresh = if data.refresh_token.trim().is_empty() {
        refresh_token.to_string()
    } else {
        data.refresh_token
    };
    Ok((data.auth_token, next_refresh))
}

pub fn relogin(username: &str, password: &str, refresh_token: Option<&str>) -> ApiResult<Token> {
    if let Some(rt) = refresh_token
        && !rt.is_empty()
    {
        match refresh_access_token(rt) {
            Ok((access, refresh)) => {
                return Ok(Token {
                    access_token: access,
                    refresh_token: refresh,
                });
            }
            Err(e) => {
                log::debug!(
                    "[openschool-api] refresh failed ({}), using full login",
                    e.kind().code()
                );
            }
        }
    }

    Auth::new().login_blocking(username, password)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_decode_html_entities() {
        let input = "&#x41D;&#x435;&#x432;&#x435;&#x440;&#x43D;&#x43E;&#x435; &amp; test";
        assert_eq!(parser::decode_html_entities(input), "Неверное & test");
    }

    #[test]
    fn test_extract_login_error() {
        let html = r#"
            <div class="alert alert-danger">
            <div class="danger validation-summary-errors" data-valmsg-summary="true"><ul><li>&#x41D;&#x435;&#x432;&#x435;&#x440;&#x43D;&#x43E;&#x435; &#x438;&#x43C;&#x44F; &#x43F;&#x43E;&#x43B;&#x44C;&#x437;&#x43E;&#x432;&#x430;&#x442;&#x435;&#x43B;&#x44F; &#x438;&#x43B;&#x438; &#x43F;&#x430;&#x440;&#x43E;&#x43B;&#x44C;</li>
            </ul></div></div>
        "#;
        assert_eq!(
            extract_login_error(html),
            Some("Неверное имя пользователя или пароль".into())
        );
    }

    #[test]
    fn empty_access_tokens_are_rejected() {
        let error = token_from_response(
            AuthResponse {
                auth_token: "  ".into(),
                refresh_token: "refresh".into(),
            },
            "login",
        )
        .expect_err("an empty access token must not create a session");
        assert_eq!(error.kind(), ApiErrorKind::Parse);
        assert!(error.to_string().contains("no access token"));
    }

    #[test]
    fn preauthorized_data_stays_one_encoded_path_segment() {
        assert_eq!(
            extract_uuid("https://oauth.example/preauthorized?data=abc%2Fdef%3Fnext"),
            Some("abc/def?next".into())
        );
        assert_eq!(
            extract_uuid("https://oauth.example/preauthorized?data=abc/def"),
            Some("abc/def".into())
        );
        assert_eq!(
            extract_uuid("https://oauth.example/preauthorized?data=abc%00def"),
            None
        );
    }

    #[test]
    fn test_extract_token_usi() {
        let token = "eyJ0eXAiOiJKV1QiLCJhbGciOiJIUzI1NiJ9.eyJqdGkiOiIwMDAwMDAwMC0wMDAwLTQwMDAtODAwMC0wMDAwMDAwMDAwMDAiLCJzdWIiOiJBVVRIIiwiaWF0IjoxNzAwMDAwMDAwLCJleHAiOjE3MDAwMDM2MDAsInVzaSI6IjExMTExMTExLTExMTEtNDExMS04MTExLTExMTExMTExMTExMSJ9.synthetic-signature-not-a-secret";
        let usi = extract_token_usi(token);
        assert_eq!(
            usi,
            Some("11111111-1111-4111-8111-111111111111".to_string())
        );
    }

    #[test]
    fn token_expiry_is_read_without_verifying_the_signature() {
        let token = "eyJ0eXAiOiJKV1QiLCJhbGciOiJIUzI1NiJ9.eyJleHAiOjE3MDAwMDM2MDB9.signature";
        assert_eq!(extract_token_exp(token), Some(1_700_003_600));
        assert_eq!(extract_token_exp("not-a-jwt"), None);
        assert_eq!(
            extract_token_exp("a.eyJleHAiOiJub3QtYS10aW1lc3RhbXAifQ.c"),
            None
        );
    }

    #[test]
    fn test_validate_parent_password() {
        assert!(validate_parent_password("*TestPassw0rdX").is_ok());

        assert!(validate_parent_password("Short1!").is_err());

        assert!(validate_parent_password("VeryLongPassword123!@#").is_err());

        assert!(validate_parent_password("PasswordSpecial!").is_err());

        assert!(validate_parent_password("password12345!").is_err());

        assert!(validate_parent_password("PASSWORD12345!").is_err());

        assert!(validate_parent_password("Password123456").is_err());

        assert!(validate_parent_password("*TestPassw0rdXП").is_err());
    }

    #[test]
    fn test_extract_meta_refresh_page() {
        let html = r#"<!DOCTYPE html>
<html lang="ru">
<head>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1" />
    <title>Выполняется вход</title>
    <meta http-equiv="refresh" content="1;url=https://diary.e-schools.by/api/v1/admin/auth/callback?code=Abc123&amp;state=schools" />
</head>
</html>"#;
        assert_eq!(
            extract_meta_refresh(html),
            Some(
                "https://diary.e-schools.by/api/v1/admin/auth/callback?code=Abc123&state=schools"
                    .to_string()
            )
        );
    }

    #[test]
    fn test_extract_meta_refresh_single_quotes_and_case() {
        let html = r#"<meta content='0; URL=/connect/authorize/callback?x=1&#x26;y=2' http-equiv=refresh>"#;
        assert_eq!(
            extract_meta_refresh(html),
            Some("/connect/authorize/callback?x=1&y=2".to_string())
        );
    }

    #[test]
    fn test_extract_meta_refresh_absent() {
        let html = r#"<html><head><title>Ошибка входа</title></head>
<body><div class="alert alert-danger">Неверное имя пользователя или пароль</div></body></html>"#;
        assert_eq!(extract_meta_refresh(html), None);
    }

    #[test]
    fn oauth_redirects_cannot_leave_the_expected_https_origin() {
        assert!(
            validate_https_origin(
                "https://oauth.rios.unibel.by/Account/Login",
                "oauth.rios.unibel.by"
            )
            .is_ok()
        );
        for unsafe_url in [
            "http://oauth.rios.unibel.by/Account/Login",
            "https://oauth.rios.unibel.by.evil.test/Account/Login",
            "https://oauth.rios.unibel.by@evil.test/Account/Login",
            "https://oauth.rios.unibel.by:444/Account/Login",
        ] {
            assert!(
                validate_https_origin(unsafe_url, "oauth.rios.unibel.by").is_err(),
                "{unsafe_url}"
            );
        }
    }
}

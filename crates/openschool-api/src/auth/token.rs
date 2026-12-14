//! Token inspection and parent-password policy.

const SPECIAL_PASSWORD_CHARS: &str = "!@#$%^*()-_=+[]{};:,.?/";

fn decode_jwt_payload(token: &str) -> Option<Vec<u8>> {
    use base64::Engine;

    let payload = token.split('.').nth(1)?;
    [
        base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(payload),
        base64::engine::general_purpose::URL_SAFE.decode(payload),
        base64::engine::general_purpose::STANDARD_NO_PAD.decode(payload),
        base64::engine::general_purpose::STANDARD.decode(payload),
    ]
    .into_iter()
    .find_map(Result::ok)
}

/// Extracts the `usi` claim from a JWT payload without verifying its signature.
/// The caller uses it only as an identifier after the API has authenticated the
/// token; this function must not be used as a trust decision.
pub fn extract_token_usi(token: &str) -> Option<String> {
    let payload_bytes = decode_jwt_payload(token)?;
    let json: serde_json::Value = serde_json::from_slice(&payload_bytes).ok()?;
    json.get("usi")?.as_str().map(str::to_owned)
}

/// Reads a JWT expiry timestamp without treating the unverified payload as
/// authenticated data.
pub fn extract_token_exp(token: &str) -> Option<u64> {
    let decoded = decode_jwt_payload(token)?;
    let value: serde_json::Value = serde_json::from_slice(&decoded).ok()?;
    value.get("exp")?.as_u64()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasswordValidationError {
    Requirements,
    ForbiddenCharacter,
}

/// Validates the temporary-password policy enforced by the school service.
pub fn validate_parent_password(password: &str) -> Result<(), PasswordValidationError> {
    for character in password.chars() {
        if character.is_whitespace()
            || matches!(
                character,
                '"' | '\'' | '\\' | '<' | '>' | '~' | '`' | '&' | '|'
            )
            || ('\u{0400}'..='\u{04FF}').contains(&character)
            || character.is_control()
        {
            return Err(PasswordValidationError::ForbiddenCharacter);
        }
    }

    let meets_requirements = (12..=15).contains(&password.chars().count())
        && password
            .chars()
            .any(|character| character.is_ascii_lowercase())
        && password
            .chars()
            .any(|character| character.is_ascii_uppercase())
        && password.chars().any(|character| character.is_ascii_digit())
        && password
            .chars()
            .any(|character| SPECIAL_PASSWORD_CHARS.contains(character));
    meets_requirements
        .then_some(())
        .ok_or(PasswordValidationError::Requirements)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_usi_from_a_standard_base64_payload() {
        let token = "eyJ0eXAiOiJKV1QiLCJhbGciOiJIUzI1NiJ9.eyJ1c2kiOiIxMTExMTExMS0xMTExLTQxMTEtODExMS0xMTExMTExMTExMTEifQ.signature";
        assert_eq!(
            extract_token_usi(token),
            Some("11111111-1111-4111-8111-111111111111".to_string())
        );
    }

    #[test]
    fn reads_expiry_without_verifying_the_signature() {
        assert_eq!(
            extract_token_exp("header.eyJleHAiOjE3MDAwMDM2MDB9.signature"),
            Some(1_700_003_600)
        );
        assert_eq!(extract_token_exp("not-a-jwt"), None);
    }

    #[test]
    fn accepts_padded_standard_base64_payloads() {
        use base64::Engine;

        let payload = base64::engine::general_purpose::STANDARD.encode(br#"{"exp":42}"#);
        assert_eq!(
            extract_token_exp(&format!("header.{payload}.signature")),
            Some(42)
        );
    }

    #[test]
    fn validates_the_parent_password_policy() {
        assert!(validate_parent_password("*TestPassw0rdX").is_ok());
        assert_eq!(
            validate_parent_password("Short1!"),
            Err(PasswordValidationError::Requirements)
        );
        assert_eq!(
            validate_parent_password("*TestPassw0rdXП"),
            Err(PasswordValidationError::ForbiddenCharacter)
        );
    }
}

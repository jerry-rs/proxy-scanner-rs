use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use validator::Validate;

use crate::models::User;
use crate::validate::{
    validate_change_password_diff, validate_not_blank, validate_username_chars,
};

#[derive(Debug, Serialize)]
pub struct AuthConfigResponse {
    pub allow_registration: bool,
}

#[derive(Debug, Deserialize, Validate)]
pub struct LoginRequest {
    #[validate(custom(function = "validate_not_blank"))]
    pub username: String,
    #[validate(length(min = 1, max = 256))]
    pub password: String,
}

#[derive(Debug, Deserialize, Validate)]
pub struct RegisterRequest {
    #[validate(
        length(min = 3, max = 32, message = "用户名长度必须在 3 到 32 个字符之间"),
        custom(
            function = "validate_username_chars",
            message = "用户名仅支持英文字母、数字及下划线、短横线或点号"
        )
    )]
    pub username: String,
    #[validate(
        length(min = 6, max = 256, message = "密码长度必须在 6 到 256 个字符之间"),
        custom(function = "validate_not_blank", message = "密码不能全为空白字符")
    )]
    pub password: String,
}

#[derive(Debug, Serialize)]
pub struct LoginResponse {
    pub access_token: String,
    pub token_type: &'static str,
    pub expires_in: u64,
}

#[derive(Debug, Serialize)]
pub struct UserResponse {
    pub id: i64,
    pub username: String,
    pub is_active: bool,
    pub created_at: Timestamp,
}

impl From<User> for UserResponse {
    fn from(user: User) -> Self {
        Self {
            id: user.id,
            username: user.username,
            is_active: user.is_active,
            created_at: user.created_at,
        }
    }
}

#[derive(Debug, Deserialize, Validate)]
#[validate(schema(
    function = "validate_change_password_diff",
    message = "新密码不能与当前密码相同"
))]
pub struct ChangePasswordRequest {
    #[validate(length(max = 256, message = "当前密码不正确"))]
    pub current_password: String,
    #[validate(
        length(min = 6, max = 256, message = "新密码长度必须在 6 到 256 个字符之间"),
        custom(function = "validate_not_blank", message = "新密码不能全为空白字符")
    )]
    pub new_password: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::format_validation_errors;

    #[test]
    fn auth_dto_validation_messages_are_preserved() {
        let bad_register = RegisterRequest {
            username: "ab!".to_string(),
            password: "      ".to_string(),
        };
        let err = bad_register.validate().unwrap_err();
        let msg = format_validation_errors(&err);
        assert!(msg.contains("用户名仅支持英文字母"), "got: {msg}");
        assert!(msg.contains("密码不能全为空白字符"), "got: {msg}");

        let same_pwd = ChangePasswordRequest {
            current_password: "secret123".to_string(),
            new_password: "secret123".to_string(),
        };
        let err = same_pwd.validate().unwrap_err();
        let msg = format_validation_errors(&err);
        assert!(msg.contains("新密码不能与当前密码相同"), "got: {msg}");

        let bad_login = LoginRequest {
            username: "   ".to_string(),
            password: "secret".to_string(),
        };
        assert!(bad_login.validate().is_err());
    }
}

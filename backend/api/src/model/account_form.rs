//! JSON bodies of the `/auth` routes. Unknown fields are refused where the
//! Python API refused them (`extra='forbid'`); lengths are checked by the
//! services so the messages match.

use serde::Deserialize;

use crate::constant::PolicyVersion;

/// `POST /auth/{provider}/start`. Every field is optional and only
/// accepted (older apps send them): the visitor is remembered whenever the
/// caller is one, and a login never records consent.
#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
#[allow(dead_code)]
pub struct LoginStartForm {
    #[serde(default, rename = "keep_guest")]
    keepGuest: bool,
    #[serde(default)]
    terms: bool,
    #[serde(default)]
    privacy: bool,
    #[serde(default)]
    age14: bool,
    #[serde(default, rename = "policy_version")]
    policyVersion: String,
}

/// `POST /auth/{provider}/complete`.
#[derive(Deserialize)]
pub struct LoginFinishForm {
    state: String,
    verifier: String,
    code: String,
}

impl LoginFinishForm {
    pub fn getState(&self) -> &str {
        &self.state
    }

    pub fn getVerifier(&self) -> &str {
        &self.verifier
    }

    pub fn getCode(&self) -> &str {
        &self.code
    }
}

/// `POST /auth/profile`.
#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct ProfileForm {
    nickname: String,
    #[serde(default)]
    photo: Option<String>,
    #[serde(default, rename = "remove_photo")]
    removePhoto: bool,
    #[serde(default)]
    terms: bool,
    #[serde(default)]
    privacy: bool,
    #[serde(default)]
    age14: bool,
    #[serde(default, rename = "policy_version")]
    policyVersion: String,
}

impl ProfileForm {
    pub fn getNickname(&self) -> &str {
        &self.nickname
    }

    /// The new photo (base64), when one was chosen.
    pub fn getPhoto(&self) -> Option<&str> {
        self.photo.as_deref().filter(|photo| !photo.is_empty())
    }

    pub fn wantsPhotoRemoved(&self) -> bool {
        self.removePhoto
    }

    /// Terms, privacy notice and age confirmed for the current version.
    pub fn acceptsCurrentPolicy(&self) -> bool {
        self.terms && self.privacy && self.age14 && self.policyVersion == PolicyVersion::Current.getText()
    }
}

/// `POST /auth/register`: the profile plus the signup ticket.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegistrationForm {
    #[serde(rename = "signup_token")]
    signupToken: String,
    #[serde(default, rename = "keep_guest")]
    keepGuest: bool,
    nickname: String,
    #[serde(default)]
    photo: Option<String>,
    #[serde(default, rename = "remove_photo")]
    removePhoto: bool,
    #[serde(default)]
    terms: bool,
    #[serde(default)]
    privacy: bool,
    #[serde(default)]
    age14: bool,
    #[serde(default, rename = "policy_version")]
    policyVersion: String,
}

impl RegistrationForm {
    pub fn getSignupToken(&self) -> &str {
        &self.signupToken
    }

    pub fn wantsToKeepVisitor(&self) -> bool {
        self.keepGuest
    }

    /// The profile part, checked like `POST /auth/profile`.
    pub fn describeProfile(&self) -> ProfileForm {
        ProfileForm {
            nickname: self.nickname.clone(),
            photo: self.photo.clone(),
            removePhoto: self.removePhoto,
            terms: self.terms,
            privacy: self.privacy,
            age14: self.age14,
            policyVersion: self.policyVersion.clone(),
        }
    }
}

/// `POST /auth/register/cancel`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SignupCancelForm {
    #[serde(rename = "signup_token")]
    signupToken: String,
}

impl SignupCancelForm {
    pub fn getSignupToken(&self) -> &str {
        &self.signupToken
    }
}

/// `POST /auth/delete`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeletionForm {
    confirmation: String,
    acknowledged: bool,
}

impl DeletionForm {
    pub fn getConfirmation(&self) -> &str {
        &self.confirmation
    }

    pub fn isAcknowledged(&self) -> bool {
        self.acknowledged
    }
}

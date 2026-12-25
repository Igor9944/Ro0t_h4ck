use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use r4_jobs::JobError;
use r4_report::ReportError;
use r4_storage::StorageError;
use serde::Serialize;
use std::fmt::Display;

#[derive(Debug, Serialize)]
struct ErrorBody {
    error: ErrorDetail,
}

#[derive(Debug, Serialize)]
struct ErrorDetail {
    code: &'static str,
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    active_jobs: Option<usize>,
}

/// Structured error returned by JSON API handlers.
#[derive(Debug)]
pub struct ApiError {
    pub status: StatusCode,
    pub code: &'static str,
    pub message: String,
    pub active_jobs: Option<usize>,
}

impl ApiError {
    pub fn new(status: StatusCode, code: &'static str, message: impl Into<String>) -> Self {
        Self {
            status,
            code,
            message: message.into(),
            active_jobs: None,
        }
    }

    pub fn bad_request(code: &'static str, message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, code, message)
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(StatusCode::NOT_FOUND, "not_found", message)
    }

    pub fn unauthorized() -> Self {
        Self::new(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "jeton de session manquant ou invalide",
        )
    }

    pub fn forbidden(code: &'static str, message: impl Into<String>) -> Self {
        Self::new(StatusCode::FORBIDDEN, code, message)
    }

    pub fn internal(code: &'static str, error: impl Display) -> Self {
        tracing::error!(%error, code, "console request failed");
        Self::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            code,
            "erreur interne de la console locale",
        )
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let body = ErrorBody {
            error: ErrorDetail {
                code: self.code,
                message: self.message,
                active_jobs: self.active_jobs,
            },
        };
        (self.status, Json(body)).into_response()
    }
}

impl From<JobError> for ApiError {
    fn from(error: JobError) -> Self {
        match error {
            JobError::Storage(error) => Self::internal("storage_error", error),
            JobError::Plan(error) => Self::new(
                StatusCode::UNPROCESSABLE_ENTITY,
                "invalid_plan",
                error.to_string(),
            ),
            JobError::InvalidConfig(message) => Self::bad_request("invalid_config", message),
            JobError::NotFound(id) => Self::new(
                StatusCode::NOT_FOUND,
                "job_not_found",
                format!("tâche introuvable: {id}"),
            ),
            JobError::NotActive(id) => Self::new(
                StatusCode::CONFLICT,
                "job_not_active",
                format!("la tâche {id} n'est plus active"),
            ),
            JobError::ActiveJobs(count) => {
                let mut error = Self::new(
                    StatusCode::CONFLICT,
                    "active_jobs",
                    format!(
                        "{count} tâche(s) active(s) doivent être annulées ou forcées avant l'arrêt"
                    ),
                );
                error.active_jobs = Some(count);
                error
            }
            JobError::Validation(error) => {
                let code = match &error {
                    r4_domain::console::ScanValidationError::AuthorizationRequired(_) => {
                        "target_not_allowed"
                    }
                    r4_domain::console::ScanValidationError::PublicTarget(_) => {
                        "target_not_allowed"
                    }
                    r4_domain::console::ScanValidationError::UnsupportedMethod(_) => {
                        "unsupported_method"
                    }
                    r4_domain::console::ScanValidationError::TooManyTargets { .. } => {
                        "too_many_targets"
                    }
                    _ => "invalid_plan",
                };
                Self::new(StatusCode::UNPROCESSABLE_ENTITY, code, error.to_string())
            }
        }
    }
}

impl From<StorageError> for ApiError {
    fn from(error: StorageError) -> Self {
        Self::internal("storage_error", error)
    }
}

impl From<ReportError> for ApiError {
    fn from(error: ReportError) -> Self {
        Self::internal("report_error", error)
    }
}

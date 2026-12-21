use r4_domain::ScanLifecycle;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LifecycleTransitionError {
    Invalid,
}

pub fn transition(
    current: ScanLifecycle,
    next: ScanLifecycle,
) -> Result<ScanLifecycle, LifecycleTransitionError> {
    let valid = matches!(
        (current, next),
        (ScanLifecycle::Created, ScanLifecycle::Validating)
            | (
                ScanLifecycle::Validating,
                ScanLifecycle::AwaitingConfirmation
            )
            | (ScanLifecycle::AwaitingConfirmation, ScanLifecycle::Queued)
            | (ScanLifecycle::Queued, ScanLifecycle::Running)
            | (ScanLifecycle::Running, ScanLifecycle::ProcessingResults)
            | (ScanLifecycle::ProcessingResults, ScanLifecycle::Persisting)
            | (ScanLifecycle::Persisting, ScanLifecycle::Completed)
            | (
                ScanLifecycle::Persisting,
                ScanLifecycle::Partial | ScanLifecycle::Failed
            )
            | (
                ScanLifecycle::Running,
                ScanLifecycle::Cancelled | ScanLifecycle::Failed | ScanLifecycle::Partial
            )
    );

    if valid {
        Ok(next)
    } else {
        Err(LifecycleTransitionError::Invalid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_documented_transition() {
        assert_eq!(
            transition(ScanLifecycle::Created, ScanLifecycle::Validating),
            Ok(ScanLifecycle::Validating)
        );
    }

    #[test]
    fn rejects_invalid_transition() {
        assert_eq!(
            transition(ScanLifecycle::Created, ScanLifecycle::Completed),
            Err(LifecycleTransitionError::Invalid)
        );
    }
}

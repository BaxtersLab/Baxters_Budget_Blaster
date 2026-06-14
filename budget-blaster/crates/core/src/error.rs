use std::fmt;

#[derive(Debug)]
pub enum BudgetError {
    UnreadableImage,
    AmbiguousData(String),
    UnsupportedFormat,
    InternalError(String),
    IoError(String),
    HttpError(String),
    ParseError(String),
    LedgerError(String),
}

impl fmt::Display for BudgetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BudgetError::UnreadableImage => write!(f, "unreadable_image"),
            BudgetError::AmbiguousData(msg) => write!(f, "ambiguous_data: {}", msg),
            BudgetError::UnsupportedFormat => write!(f, "unsupported_format"),
            BudgetError::InternalError(msg) => write!(f, "internal_error: {}", msg),
            BudgetError::IoError(msg) => write!(f, "io_error: {}", msg),
            BudgetError::HttpError(msg) => write!(f, "http_error: {}", msg),
            BudgetError::ParseError(msg) => write!(f, "parse_error: {}", msg),
            BudgetError::LedgerError(msg) => write!(f, "ledger_error: {}", msg),
        }
    }
}

impl std::error::Error for BudgetError {}

impl From<std::io::Error> for BudgetError {
    fn from(e: std::io::Error) -> Self {
        BudgetError::IoError(e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_unreadable_image() {
        assert_eq!(BudgetError::UnreadableImage.to_string(), "unreadable_image");
    }

    #[test]
    fn display_ambiguous_data() {
        let e = BudgetError::AmbiguousData("two accounts found".to_string());
        assert!(e.to_string().contains("ambiguous_data"));
    }

    #[test]
    fn from_io_error() {
        let io_err = std::io::Error::new(std::io::ErrorKind::NotFound, "file missing");
        let budget_err = BudgetError::from(io_err);
        assert!(matches!(budget_err, BudgetError::IoError(_)));
    }
}

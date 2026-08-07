//! Zsh-compatible lexer.
//!
//! Tokenizes zsh source into a stream of [`Token`]s. The lexer is
//! context-aware: quoting state, heredoc delimiters, and alias
//! expansion all influence tokenization (matching zsh behavior).

pub mod ansi_c;
mod cursor;
mod lexer;
mod token;
mod words;

pub use lexer::Lexer;
pub use token::{Span, Token, TokenKind};
pub use words::split_words;

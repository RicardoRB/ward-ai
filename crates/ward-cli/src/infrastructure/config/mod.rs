//! Reading `ward.toml`.

mod analysis_parser;
mod coverage_parser;
mod api_compat_parser;
mod cache_parser;
mod dependency_parser;
mod gate_parser;
mod openapi_parser;
mod secrets_parser;
mod toml_reader;

pub use toml_reader::TomlConfigurationReader;

//! The public API of a project, read from its sources: types and members, and the reader contract.

mod member;
mod reader;
mod types;

pub use member::{ApiMember, ApiMemberKind, ApiModifier, ApiModifiers, ApiParameter};
pub use reader::{ApiSurfaceError, ApiSurfaceReader, LibraryExists};
pub use types::{
    ApiLocation, ApiType, ApiTypeKind, ApiTypeParameter, ApiTypeRef, ApiVisibility,
};

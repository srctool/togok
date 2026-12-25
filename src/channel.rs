//! Identitas ditentukan saat kompilasi. Memindahkan atau mengganti nama
//! aplikasi tidak boleh mengubah profil data maupun jalur pembaruannya.
pub const PRODUCTION: bool = cfg!(feature = "production");
pub const NAME: &str = if PRODUCTION { "Togok" } else { "Togok Dev" };
pub const DATA_DIR: &str = if PRODUCTION { ".togok" } else { ".togok-dev" };
pub const ROOT_DIR: &str = if PRODUCTION { "/Users/Shared/togok-root" } else { "/Users/Shared/togok-dev-root" };
pub const PROD_ID: &str = "local.togok";
pub const DEV_ID: &str = "local.togok.dev";
pub const BUNDLE_ID: &str = if PRODUCTION { PROD_ID } else { DEV_ID };

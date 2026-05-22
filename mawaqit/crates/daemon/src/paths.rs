use std::path::PathBuf;

pub fn home_dir() -> PathBuf {
    std::env::var("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("/tmp"))
}

pub fn data_dir() -> PathBuf {
    std::env::var("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| home_dir().join(".local").join("share"))
        .join("mawaqit")
}

pub fn db_path() -> PathBuf {
    data_dir().join("mawaqit.db")
}

pub fn asset_dir() -> PathBuf {
    data_dir().join("assets")
}

use crate::cancel::CancelFlag;
use crate::error::AppError;
use crate::model::{Entry, KnownLocation, VolumeInfo};
use std::path::Path;

pub trait FileSystemProvider: Send + Sync {
    fn list_volumes(&self) -> Result<Vec<VolumeInfo>, AppError>;
    fn known_locations(&self) -> Result<Vec<KnownLocation>, AppError>;
    fn list_dir_stream(
        &self,
        path: &Path,
        show_hidden: bool,
        cancel: &CancelFlag,
        on_batch: &mut dyn FnMut(Vec<Entry>),
    ) -> Result<usize, AppError>;
    fn metadata(&self, path: &Path) -> Result<Entry, AppError>;
    fn create_folder(&self, parent: &Path, name: &str) -> Result<Entry, AppError>;
    fn rename(&self, path: &Path, new_name: &str) -> Result<Entry, AppError>;
    fn delete(&self, path: &Path, to_trash: bool) -> Result<(), AppError>;
    fn open(&self, path: &Path) -> Result<(), AppError>;
}

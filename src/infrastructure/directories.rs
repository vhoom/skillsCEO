use crate::domain::directory::DirectoryKind;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

/// 读取链接类型。`path` 为文件或目录路径。
pub fn kind(path: &Path) -> io::Result<DirectoryKind> {
    if !fs::symlink_metadata(path)?.file_type().is_symlink() {
        return Ok(DirectoryKind::Normal);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::{
            Storage::FileSystem::{FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT},
            System::SystemServices::{IO_REPARSE_TAG_MOUNT_POINT, IO_REPARSE_TAG_SYMLINK},
        };
        let file = fs::OpenOptions::new()
            .access_mode(0)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
            .open(path)?;
        Ok(match reparse_tag(&file)? {
            IO_REPARSE_TAG_SYMLINK => DirectoryKind::SymbolicLink,
            IO_REPARSE_TAG_MOUNT_POINT => DirectoryKind::Junction(fs::read_link(path)?),
            _ => DirectoryKind::OtherLink,
        })
    }
    #[cfg(not(windows))]
    {
        Ok(DirectoryKind::SymbolicLink)
    }
}

/// 读取已打开入口的重解析标记。`file` 为未跟随链接的句柄。
#[cfg(windows)]
pub(super) fn reparse_tag(file: &fs::File) -> io::Result<u32> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_TAG_INFO, FileAttributeTagInfo, GetFileInformationByHandleEx,
    };
    let mut info = FILE_ATTRIBUTE_TAG_INFO::default();
    let success = unsafe {
        GetFileInformationByHandleEx(
            file.as_raw_handle(),
            FileAttributeTagInfo,
            (&raw mut info).cast(),
            size_of::<FILE_ATTRIBUTE_TAG_INFO>() as _,
        )
    };
    if success == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(info.ReparseTag)
    }
}

/// 打开目录选择窗口。`frame` 为父窗口，`title` 为窗口标题。
pub fn choose(frame: &eframe::Frame, title: &str) -> Option<PathBuf> {
    let mut dialog = rfd::FileDialog::new().set_title(title).set_parent(frame);
    if let Ok(home) = super::paths::user_directory() {
        dialog = dialog.set_directory(home);
    }
    dialog.pick_folder()
}

/// 用系统关联程序打开路径。`path` 为绝对目录或文件路径。
pub fn open(path: &Path) -> io::Result<()> {
    let program = if cfg!(target_os = "windows") {
        "explorer.exe"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    std::process::Command::new(program)
        .arg(path)
        .spawn()
        .map(|_| ())
}

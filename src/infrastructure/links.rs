#[cfg(windows)]
use std::fs;
use std::{io, path::Path};

/// 按句柄移除已确认的目录联接。`path` 为入口，`target` 为扫描记录的目标；入口变化时返回 false。
#[cfg(windows)]
pub fn remove_junction(path: &Path, target: &Path) -> io::Result<bool> {
    use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
    use windows_sys::Win32::{
        Storage::FileSystem::{
            DELETE, FILE_DISPOSITION_INFO, FILE_FLAG_BACKUP_SEMANTICS,
            FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES, FILE_SHARE_READ,
            FileDispositionInfo, SetFileInformationByHandle,
        },
        System::SystemServices::IO_REPARSE_TAG_MOUNT_POINT,
    };
    let entry = fs::OpenOptions::new()
        .access_mode(DELETE | FILE_READ_ATTRIBUTES)
        .share_mode(FILE_SHARE_READ)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS)
        .open(path)?;
    if super::directories::reparse_tag(&entry)? != IO_REPARSE_TAG_MOUNT_POINT
        || fs::read_link(path)? != target
    {
        return Ok(false);
    }
    let disposition = FILE_DISPOSITION_INFO { DeleteFile: true };
    let success = unsafe {
        SetFileInformationByHandle(
            entry.as_raw_handle(),
            FileDispositionInfo,
            (&raw const disposition).cast(),
            size_of::<FILE_DISPOSITION_INFO>() as _,
        )
    };
    if success == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(true)
    }
}

/// 在不支持 Windows 目录联接的平台跳过入口。`_path` 为入口，`_target` 为目标。
#[cfg(not(windows))]
pub fn remove_junction(_path: &Path, _target: &Path) -> io::Result<bool> {
    Ok(false)
}

/// 创建目录链接。`source` 为真实源目录，`destination` 为尚不存在的目标路径。
#[cfg(unix)]
pub fn create(source: &Path, destination: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(source, destination)
}

/// 创建目录联接。`source` 为真实源目录，`destination` 为尚不存在的目标路径。
#[cfg(windows)]
pub fn create(source: &Path, destination: &Path) -> io::Result<()> {
    use std::os::windows::{ffi::OsStrExt, fs::OpenOptionsExt, io::AsRawHandle};
    use windows_sys::Win32::{
        Storage::FileSystem::{FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT},
        System::{
            IO::DeviceIoControl, Ioctl::FSCTL_SET_REPARSE_POINT,
            SystemServices::IO_REPARSE_TAG_MOUNT_POINT,
        },
    };
    let source = fs::canonicalize(source)?;
    let mut substitute: Vec<u16> = source.as_os_str().encode_wide().collect();
    // canonicalize 返回扩展绝对路径；转换为目录联接所需的 NT 路径前缀。
    if substitute.starts_with(&[92, 92, 63, 92]) {
        substitute[1] = 63;
    } else {
        return Err(io::Error::other(
            "Expected an extended absolute source path",
        ));
    }
    let printable: Vec<u16> = source.as_os_str().encode_wide().collect();
    let data_length = 8 + (substitute.len() + printable.len() + 2) * 2;
    if data_length + 8 > 16_384 {
        return Err(io::Error::other("Directory link target is too long"));
    }
    let mut buffer = Vec::with_capacity(data_length + 8);
    buffer.extend_from_slice(&IO_REPARSE_TAG_MOUNT_POINT.to_le_bytes());
    for value in [
        data_length as u16,
        0,
        0,
        (substitute.len() * 2) as u16,
        ((substitute.len() + 1) * 2) as u16,
        (printable.len() * 2) as u16,
    ] {
        buffer.extend_from_slice(&value.to_le_bytes());
    }
    for value in substitute.iter().chain(&[0]).chain(&printable).chain(&[0]) {
        buffer.extend_from_slice(&value.to_le_bytes());
    }
    fs::create_dir(destination)?;
    let result = (|| {
        let directory = fs::OpenOptions::new()
            .write(true)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
            .open(destination)?;
        let mut returned = 0;
        // 句柄、输入缓冲与返回长度在同步调用期间保持有效。
        let success = unsafe {
            DeviceIoControl(
                directory.as_raw_handle(),
                FSCTL_SET_REPARSE_POINT,
                buffer.as_ptr().cast(),
                buffer.len() as u32,
                std::ptr::null_mut(),
                0,
                &mut returned,
                std::ptr::null_mut(),
            )
        };
        if success == 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    })();
    if result.is_err() {
        fs::remove_dir(destination)?;
    }
    result
}

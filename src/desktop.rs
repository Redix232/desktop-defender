use std::{
    collections::HashMap,
    env, fs,
    mem::size_of,
    os::windows::{ffi::OsStrExt, fs::MetadataExt},
    path::{Path, PathBuf},
    ptr::{null, null_mut},
};
use windows_sys::Win32::Foundation::{CloseHandle, POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_SYSTEM, GetFileAttributesW, INVALID_FILE_ATTRIBUTES,
    SetFileAttributesW,
};
use windows_sys::Win32::System::Diagnostics::Debug::{ReadProcessMemory, WriteProcessMemory};
use windows_sys::Win32::System::Memory::{
    MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE, VirtualAllocEx, VirtualFreeEx,
};
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_VM_OPERATION, PROCESS_VM_READ, PROCESS_VM_WRITE,
};
use windows_sys::Win32::UI::Controls::{
    LVIF_TEXT, LVIR_ICON, LVITEMW, LVM_GETITEMCOUNT, LVM_GETITEMRECT, LVM_GETITEMTEXTW,
};
use windows_sys::Win32::UI::Shell::{
    FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, SHFILEOPSTRUCTW,
    SHFileOperationW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GetWindowThreadProcessId, SendMessageW,
};

use crate::game::{DesktopItem, Vec2};

#[derive(Debug)]
struct HiddenRecord {
    path: PathBuf,
    original_attributes: u32,
}

pub struct DesktopGuard {
    desktop: PathBuf,
    hidden: Vec<HiddenRecord>,
}

impl DesktopGuard {
    pub fn new() -> Self {
        Self {
            desktop: desktop_directory(),
            hidden: Vec::new(),
        }
    }

    pub fn scan(&self) -> Vec<DesktopItem> {
        let positions = desktop_icon_positions();
        let executable = env::current_exe()
            .ok()
            .and_then(|path| path.canonicalize().ok());
        let Ok(entries) = fs::read_dir(&self.desktop) else {
            return Vec::new();
        };
        let mut items = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(metadata) = entry.metadata() else {
                continue;
            };
            let attributes = metadata.file_attributes();
            if attributes & (FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM) != 0 {
                continue;
            }
            if entry
                .file_name()
                .to_string_lossy()
                .eq_ignore_ascii_case("desktop.ini")
            {
                continue;
            }
            let canonical = path.canonicalize().unwrap_or_else(|_| path.clone());
            if executable
                .as_ref()
                .is_some_and(|exe| exe.starts_with(&canonical))
            {
                continue;
            }

            let display_name = entry.file_name().to_string_lossy().into_owned();
            if display_name.eq_ignore_ascii_case("Desktop Defender - Zwyciestwo.url") {
                continue;
            }
            let is_tower = is_tower_text_file(&path, metadata.is_file());
            let is_wall = is_wall_folder(&path, metadata.is_dir());
            items.push(DesktopItem {
                path,
                display_name,
                is_tower,
                is_wall,
                position: position_for_name(&positions, &entry.file_name().to_string_lossy()),
            });
        }
        items.sort_by_key(|item| item.display_name.to_lowercase());
        items
    }

    pub fn hide(&mut self, path: &Path) -> bool {
        if !path.starts_with(&self.desktop) || self.hidden.iter().any(|record| record.path == path)
        {
            return false;
        }
        let wide = wide_path(path);
        let attributes = unsafe { GetFileAttributesW(wide.as_ptr()) };
        if attributes == INVALID_FILE_ATTRIBUTES || attributes & FILE_ATTRIBUTE_HIDDEN != 0 {
            return false;
        }

        self.hidden.push(HiddenRecord {
            path: path.to_path_buf(),
            original_attributes: attributes,
        });
        if unsafe { SetFileAttributesW(wide.as_ptr(), attributes | FILE_ATTRIBUTE_HIDDEN) } == 0 {
            self.hidden.pop();
            return false;
        }
        true
    }

    pub fn recycle(&mut self, path: &Path) -> bool {
        if !path.starts_with(&self.desktop) || !path.exists() {
            return false;
        }
        let Ok(desktop) = self.desktop.canonicalize() else {
            return false;
        };
        let Some(parent) = path.parent().and_then(|parent| parent.canonicalize().ok()) else {
            return false;
        };
        if !parent.starts_with(&desktop) {
            return false;
        }

        // A tower or wall source may already be hidden. Restore its original
        // attributes before sending it to the Recycle Bin.
        if let Some(index) = self.hidden.iter().position(|record| record.path == path) {
            let record = self.hidden.remove(index);
            let wide = wide_path(path);
            if unsafe { SetFileAttributesW(wide.as_ptr(), record.original_attributes) } == 0 {
                self.hidden.insert(index, record);
                return false;
            }
        }

        // SHFileOperation requires a double-null-terminated path list.
        let mut from = wide_path(path);
        from.push(0);
        let mut operation = SHFILEOPSTRUCTW {
            wFunc: FO_DELETE,
            pFrom: from.as_ptr(),
            fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT) as u16,
            ..Default::default()
        };
        unsafe { SHFileOperationW(&raw mut operation) == 0 && operation.fAnyOperationsAborted == 0 }
    }

    pub fn create_victory_trophy(&self) -> std::io::Result<PathBuf> {
        let trophy_dir = env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(env::temp_dir)
            .join("DesktopDefender");
        fs::create_dir_all(&trophy_dir)?;
        let icon_path = trophy_dir.join("victory-trophy.ico");
        let source = image::load_from_memory(include_bytes!("../assets/trophy.png"))
            .map_err(std::io::Error::other)?
            .into_rgba8();
        let icon =
            image::imageops::resize(&source, 256, 256, image::imageops::FilterType::Lanczos3);
        image::DynamicImage::ImageRgba8(icon)
            .save_with_format(&icon_path, image::ImageFormat::Ico)
            .map_err(std::io::Error::other)?;

        let executable = env::current_exe()?;
        let target = executable.to_string_lossy().replace('\\', "/");
        let shortcut = self.desktop.join("Desktop Defender - Zwyciestwo.url");
        fs::write(
            &shortcut,
            format!(
                "[InternetShortcut]\r\nURL=file:///{target}\r\nIconFile={}\r\nIconIndex=0\r\n",
                icon_path.display()
            ),
        )?;
        Ok(shortcut)
    }
}

fn desktop_directory() -> PathBuf {
    if let Some(one_drive) = env::var_os("OneDrive") {
        let path = PathBuf::from(one_drive).join("Desktop");
        if path.is_dir() {
            return path;
        }
    }
    env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(env::temp_dir)
        .join("Desktop")
}

fn is_tower_text_file(path: &Path, is_file: bool) -> bool {
    is_file
        && path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| extension.eq_ignore_ascii_case("txt"))
        && path
            .file_stem()
            .is_some_and(|name| name.to_string_lossy().to_lowercase().contains("tower"))
}

fn wide_path(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain(Some(0)).collect()
}

fn position_for_name(positions: &HashMap<String, Vec2>, file_name: &str) -> Option<Vec2> {
    let exact = file_name.to_lowercase();
    if let Some(position) = positions.get(&exact) {
        return Some(*position);
    }
    Path::new(file_name)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .and_then(|stem| positions.get(&stem.to_lowercase()).copied())
}

fn is_wall_folder(path: &Path, is_directory: bool) -> bool {
    is_directory
        && path.file_name().is_some_and(|name| {
            name.to_string_lossy()
                .to_ascii_lowercase()
                .starts_with("wall")
        })
}

fn wide_string(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}

fn desktop_icon_positions() -> HashMap<String, Vec2> {
    // The desktop is a SysListView32 owned by Explorer. Messages that return pointers
    // must use a small buffer allocated in Explorer's process.
    unsafe {
        let list_view = find_desktop_list_view();
        if list_view.is_null() {
            return HashMap::new();
        }
        let mut process_id = 0;
        GetWindowThreadProcessId(list_view, &mut process_id);
        if process_id == 0 {
            return HashMap::new();
        }
        let process = OpenProcess(
            PROCESS_QUERY_INFORMATION | PROCESS_VM_OPERATION | PROCESS_VM_READ | PROCESS_VM_WRITE,
            0,
            process_id,
        );
        if process.is_null() {
            return HashMap::new();
        }

        const TEXT_CAPACITY: usize = 260;
        let item_size = size_of::<LVITEMW>();
        let allocation_size = item_size + TEXT_CAPACITY * size_of::<u16>();
        let remote = VirtualAllocEx(
            process,
            null(),
            allocation_size,
            MEM_COMMIT | MEM_RESERVE,
            PAGE_READWRITE,
        );
        if remote.is_null() {
            CloseHandle(process);
            return HashMap::new();
        }

        let remote_text = remote.byte_add(item_size).cast::<u16>();
        let count = SendMessageW(list_view, LVM_GETITEMCOUNT, 0, 0).max(0) as usize;
        let mut result = HashMap::new();
        for index in 0..count {
            let item = LVITEMW {
                mask: LVIF_TEXT,
                iItem: index as i32,
                iSubItem: 0,
                pszText: remote_text,
                cchTextMax: TEXT_CAPACITY as i32,
                ..Default::default()
            };
            if WriteProcessMemory(
                process,
                remote,
                (&raw const item).cast(),
                item_size,
                null_mut(),
            ) == 0
            {
                continue;
            }
            let length = SendMessageW(list_view, LVM_GETITEMTEXTW, index, remote as isize);
            if length <= 0 {
                continue;
            }
            let mut text = [0u16; TEXT_CAPACITY];
            if ReadProcessMemory(
                process,
                remote_text.cast(),
                text.as_mut_ptr().cast(),
                TEXT_CAPACITY * size_of::<u16>(),
                null_mut(),
            ) == 0
            {
                continue;
            }

            // LVM_GETITEMRECT returns the real icon bounds. This avoids guessing the
            // centre with DPI- and layout-dependent offsets.
            let request = RECT {
                left: LVIR_ICON as i32,
                ..Default::default()
            };
            if WriteProcessMemory(
                process,
                remote,
                (&raw const request).cast(),
                size_of::<RECT>(),
                null_mut(),
            ) == 0
                || SendMessageW(list_view, LVM_GETITEMRECT, index, remote as isize) == 0
            {
                continue;
            }
            let mut icon_rect = RECT::default();
            if ReadProcessMemory(
                process,
                remote,
                (&raw mut icon_rect).cast(),
                size_of::<RECT>(),
                null_mut(),
            ) == 0
            {
                continue;
            }
            let mut centre = POINT {
                x: icon_rect.left + (icon_rect.right - icon_rect.left) / 2,
                y: icon_rect.top + (icon_rect.bottom - icon_rect.top) / 2,
            };
            ClientToScreen(list_view, &mut centre);
            let label = String::from_utf16_lossy(&text[..length as usize]).to_lowercase();
            result.insert(label, Vec2::new(centre.x as f32, centre.y as f32));
        }
        VirtualFreeEx(process, remote, 0, MEM_RELEASE);
        CloseHandle(process);
        result
    }
}

unsafe fn find_desktop_list_view() -> windows_sys::Win32::Foundation::HWND {
    let progman_class = wide_string("Progman");
    let worker_class = wide_string("WorkerW");
    let def_view_class = wide_string("SHELLDLL_DefView");
    let list_class = wide_string("SysListView32");
    let folder_view = wide_string("FolderView");

    let progman = unsafe { FindWindowExW(null_mut(), null_mut(), progman_class.as_ptr(), null()) };
    let mut def_view = if progman.is_null() {
        null_mut()
    } else {
        unsafe { FindWindowExW(progman, null_mut(), def_view_class.as_ptr(), null()) }
    };
    if def_view.is_null() {
        let mut worker = null_mut();
        loop {
            worker = unsafe { FindWindowExW(null_mut(), worker, worker_class.as_ptr(), null()) };
            if worker.is_null() {
                break;
            }
            def_view =
                unsafe { FindWindowExW(worker, null_mut(), def_view_class.as_ptr(), null()) };
            if !def_view.is_null() {
                break;
            }
        }
    }
    if def_view.is_null() {
        return null_mut();
    }
    unsafe {
        FindWindowExW(
            def_view,
            null_mut(),
            list_class.as_ptr(),
            folder_view.as_ptr(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_hidden_extension_to_desktop_label() {
        let mut positions = HashMap::new();
        positions.insert("tower".to_owned(), Vec2::new(123.0, 456.0));
        let position = position_for_name(&positions, "tower.txt").unwrap();
        assert_eq!(position.x, 123.0);
        assert_eq!(position.y, 456.0);
    }

    #[test]
    fn wall_prefix_accepts_copies_but_rejects_non_prefixes_and_files() {
        assert!(is_wall_folder(Path::new("wall"), true));
        assert!(is_wall_folder(Path::new("Wall - Kopia"), true));
        assert!(is_wall_folder(Path::new("wall (2)"), true));
        assert!(is_wall_folder(Path::new("wall_backup"), true));
        assert!(!is_wall_folder(Path::new("mywall"), true));
        assert!(!is_wall_folder(Path::new("wall.txt"), false));
    }

    #[test]
    fn tower_accepts_any_txt_name_containing_tower() {
        assert!(is_tower_text_file(Path::new("tower.txt"), true));
        assert!(is_tower_text_file(Path::new("moja tower 2.TXT"), true));
        assert!(is_tower_text_file(
            Path::new("watchtower - kopia.txt"),
            true
        ));
        assert!(!is_tower_text_file(Path::new("tower.md"), true));
        assert!(!is_tower_text_file(Path::new("tower.txt"), false));
        assert!(!is_tower_text_file(Path::new("dzialko.txt"), true));
    }

    #[test]
    fn trophy_asset_can_be_encoded_as_windows_icon() {
        let source = image::load_from_memory(include_bytes!("../assets/trophy.png"))
            .unwrap()
            .into_rgba8();
        let icon =
            image::imageops::resize(&source, 256, 256, image::imageops::FilterType::Lanczos3);
        let mut output = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(icon)
            .write_to(&mut output, image::ImageFormat::Ico)
            .unwrap();
        assert!(output.into_inner().len() > 1_000);
    }

    #[test]
    #[ignore = "requires an interactive Windows Explorer desktop"]
    fn desktop_positions_are_readable() {
        assert!(!desktop_icon_positions().is_empty());
    }
}

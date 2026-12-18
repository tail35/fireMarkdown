//! 文档层：IO、标签数据模型。
pub mod io;

use std::path::PathBuf;

/// 一个打开的标签页对应的文档元数据
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocMeta {
    pub name: String,
    pub path: Option<PathBuf>,
    pub dirty: bool,
}

impl DocMeta {
    /// 未保存的新文档
    pub fn unsaved(name: impl Into<String>) -> Self {
        Self { name: name.into(), path: None, dirty: true }
    }

    /// 从磁盘路径构造
    pub fn from_path(path: PathBuf) -> Self {
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        Self { name, path: Some(path), dirty: false }
    }

    /// 是否有磁盘路径（决定标签右键菜单两项是否可用）
    pub fn can_copy_path(&self) -> bool {
        self.path.is_some()
    }

    /// 绝对路径字符串
    pub fn full_path(&self) -> Option<String> {
        self.path.as_ref().map(|p| io::display_path(p))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsaved_doc_disables_copy() {
        let d = DocMeta::unsaved("未命名");
        assert!(!d.can_copy_path());
        assert!(d.full_path().is_none());
        assert!(d.dirty);
    }

    #[test]
    fn from_path_enables_copy() {
        // 用平台原生路径构造，避免正斜杠在 Windows 上被当作相对路径
        let p = if cfg!(windows) {
            PathBuf::from(r"D:\docs\a.md")
        } else {
            PathBuf::from("/docs/a.md")
        };
        let d = DocMeta::from_path(p);
        assert!(d.can_copy_path());
        assert_eq!(d.name, "a.md");
        let expected = if cfg!(windows) { r"D:\docs\a.md" } else { "/docs/a.md" };
        assert_eq!(d.full_path().unwrap(), expected);
    }
}

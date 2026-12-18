//! 文档 IO：UTF-8/GBK 编码探测、原子写、无损往返。
//! 对应 TEST_CASES.md 的 UT-IO 系列。

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

/// 支持的文本编码
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Encoding {
    Utf8,
    Utf8Bom,
    Gbk,
}

impl Encoding {
    pub fn label(self) -> &'static str {
        match self {
            Encoding::Utf8 => "UTF-8",
            Encoding::Utf8Bom => "UTF-8 BOM",
            Encoding::Gbk => "GBK",
        }
    }
}

/// 编码探测结果
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decoded {
    pub text: String,
    pub encoding: Encoding,
    pub has_bom: bool,
}

/// 探测并解码：BOM > UTF-8 合法性 > GBK 回退
pub fn decode_bytes(bytes: &[u8]) -> Decoded {
    // 1. BOM
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        let body = &bytes[3..];
        return Decoded {
            text: String::from_utf8_lossy(body).into_owned(),
            encoding: Encoding::Utf8Bom,
            has_bom: true,
        };
    }
    // 2. 合法 UTF-8
    if let Ok(s) = std::str::from_utf8(bytes) {
        return Decoded {
            text: s.to_string(),
            encoding: Encoding::Utf8,
            has_bom: false,
        };
    }
    // 3. GBK 回退（encoding_rs 的 GBK 解码器）
    let (cow, _encoding, had_errors) = encoding_rs::GBK.decode(bytes);
    Decoded {
        text: cow.into_owned(),
        encoding: Encoding::Gbk,
        has_bom: had_errors,
    }
}

/// 按编码重新编码
pub fn encode_text(text: &str, enc: Encoding) -> Vec<u8> {
    match enc {
        Encoding::Utf8 => text.as_bytes().to_vec(),
        Encoding::Utf8Bom => {
            let mut v = vec![0xEF, 0xBB, 0xBF];
            v.extend_from_slice(text.as_bytes());
            v
        }
        Encoding::Gbk => {
            let (cow, _, _) = encoding_rs::GBK.encode(text);
            cow.into_owned()
        }
    }
}

/// 读取文件（自动探测编码）
pub fn read_file(path: &Path) -> std::io::Result<Decoded> {
    let bytes = fs::read(path)?;
    Ok(decode_bytes(&bytes))
}

/// 原子写：先写同目录临时文件，再 rename 覆盖，避免半写损坏。
/// Windows 上目标存在时需先 remove。
pub fn atomic_write(path: &Path, text: &str, enc: Encoding) -> std::io::Result<()> {
    let bytes = encode_text(text, enc);
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let tmp: PathBuf = parent.join(format!(
        ".{}.{}.tmp",
        path.file_name().unwrap_or_default().to_string_lossy(),
        std::process::id()
    ));
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(&bytes)?;
        f.sync_all()?;
    }
    if path.exists() {
        // Windows 不允许 rename 覆盖已存在文件
        let _ = fs::remove_file(path);
    }
    match fs::rename(&tmp, path) {
        Ok(()) => Ok(()),
        Err(e) => {
            let _ = fs::remove_file(&tmp);
            Err(e)
        }
    }
}

/// 规范化路径为显示用的绝对路径字符串（Windows 用反斜杠）
pub fn display_path(path: &Path) -> String {
    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir().unwrap_or_default().join(path)
    };
    let s = abs.to_string_lossy().replace('/', "\\");
    // 去掉 UNC 前缀 \\?\ 便于显示
    s.strip_prefix("\\\\?\\").unwrap_or(&s).to_string()
}

/// 文件名（含扩展名）
pub fn file_name(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detect_utf8_plain() {
        let d = decode_bytes("hello 世界".as_bytes());
        assert_eq!(d.encoding, Encoding::Utf8);
        assert_eq!(d.text, "hello 世界");
    }

    #[test]
    fn detect_utf8_bom() {
        let mut b = vec![0xEF, 0xBB, 0xBF];
        b.extend_from_slice("标题".as_bytes());
        let d = decode_bytes(&b);
        assert_eq!(d.encoding, Encoding::Utf8Bom);
        assert_eq!(d.text, "标题");
        assert!(d.has_bom);
    }

    #[test]
    fn detect_gbk_fallback() {
        let gbk_bytes = encoding_rs::GBK.encode("中文内容").0.into_owned();
        let d = decode_bytes(&gbk_bytes);
        assert_eq!(d.encoding, Encoding::Gbk);
        assert_eq!(d.text, "中文内容");
    }

    #[test]
    fn encode_roundtrip() {
        for enc in [Encoding::Utf8, Encoding::Utf8Bom, Encoding::Gbk] {
            let bytes = encode_text("Markdown 文档 # 标题", enc);
            let d = decode_bytes(&bytes);
            assert_eq!(d.text, "Markdown 文档 # 标题", "encode/decode roundtrip failed for {enc:?}");
        }
    }

    #[test]
    fn display_path_uses_backslash() {
        let p = Path::new(r"D:\work\ragingfire-project\markdown-edit\a.md");
        assert_eq!(display_path(p), r"D:\work\ragingfire-project\markdown-edit\a.md");
    }

    #[test]
    fn file_name_with_extension() {
        assert_eq!(file_name(Path::new(r"D:\docs\实时通信架构设计.md")), "实时通信架构设计.md");
    }
}

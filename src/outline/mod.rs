//! 标题大纲：从 Markdown 文本提取标题，供左侧大纲点击跳转。
//! 不使用 GPUI，纯逻辑，可单测。对应 TEST_CASES.md 的 UT-OUT 系列。

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutlineItem {
    pub level: u8,       // 1..=6
    pub title: String,
    pub line: usize,     // 1-based 行号
    pub byte_offset: usize, // 该行在原文中的字节偏移
}

/// 提取标题。跳过 fenced code block 内的 `#`，跳过行首空格（允许 ≤3 个）。
pub fn parse_outline(markdown: &str) -> Vec<OutlineItem> {
    let mut items = Vec::new();
    let mut in_fence = false;
    let mut fence_char = b'`';
    let mut fence_len = 0usize;
    let mut offset = 0usize;

    for (idx, line) in markdown.split_inclusive('\n').enumerate() {
        let trimmed = line.trim_end_matches(['\n', '\r']);
        let bytes = trimmed.as_bytes();

        // fence 检测：``` 或 ~~~，≥3 个
        let fence = if bytes.first() == Some(&b'`') {
            Some(b'`')
        } else if bytes.first() == Some(&b'~') {
            Some(b'~')
        } else {
            None
        };
        if let Some(ch) = fence {
            let n = bytes.iter().take_while(|&&b| b == ch).count();
            if n >= 3 {
                if !in_fence {
                    in_fence = true;
                    fence_char = ch;
                    fence_len = n;
                } else if ch == fence_char && n >= fence_len {
                    in_fence = false;
                }
                offset += line.len();
                let _ = idx;
                continue;
            }
        }
        if in_fence {
            offset += line.len();
            continue;
        }

        // ATX 标题：1-3 空格后 1-6 个 #，其后必须有空格或行尾
        let mut i = 0usize;
        while i < bytes.len() && bytes[i] == b' ' && i < 3 {
            i += 1;
        }
        let hashes = bytes[i..].iter().take_while(|&&b| b == b'#').count();
        if (1..=6).contains(&hashes) {
            let after = i + hashes;
            if after == bytes.len() || bytes.get(after) == Some(&b' ') || bytes.get(after) == Some(&b'\t') {
                let title = trimmed[after..].trim_start_matches([' ', '\t']).trim_end();
                // 去掉结尾的 # 序列（可选闭合）
                let title = title.trim_end_matches('#').trim_end();
                if !title.is_empty() {
                    items.push(OutlineItem {
                        level: hashes as u8,
                        title: title.to_string(),
                        line: idx + 1,
                        byte_offset: offset + i,
                    });
                }
            }
        }
        offset += line.len();
    }
    items
}

/// 由 fenced code block 提取 Mermaid 源码块（供 Mermaid 渲染模块消费）
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MermaidBlock {
    pub source: String,
    pub start_line: usize,
    pub byte_offset: usize,
}

pub fn extract_mermaid_blocks(markdown: &str) -> Vec<MermaidBlock> {
    let mut blocks = Vec::new();
    let mut in_mermaid = false;
    let mut buf = String::new();
    let mut start_line = 0usize;
    let mut start_offset = 0usize;
    let mut offset = 0usize;

    for (idx, line) in markdown.split_inclusive('\n').enumerate() {
        let trimmed = line.trim_end_matches(['\n', '\r']);
        let t = trimmed.trim();
        if !in_mermaid {
            if t == "```mermaid" || t.starts_with("```mermaid ") {
                in_mermaid = true;
                buf.clear();
                start_line = idx + 2;
                start_offset = offset + line.len();
            }
        } else if t == "```" || t.starts_with("``` ") {
            blocks.push(MermaidBlock {
                source: buf.clone(),
                start_line,
                byte_offset: start_offset,
            });
            in_mermaid = false;
            buf.clear();
        } else {
            buf.push_str(trimmed);
            buf.push('\n');
        }
        offset += line.len();
    }
    blocks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_headings() {
        let md = "# Title\n\n## Section\n\n### Sub\n";
        let items = parse_outline(md);
        assert_eq!(items.len(), 3);
        assert_eq!(items[0].title, "Title");
        assert_eq!(items[0].level, 1);
        assert_eq!(items[1].line, 3);
        assert_eq!(items[2].level, 3);
    }

    #[test]
    fn ignores_hashes_in_code_fence() {
        let md = "# Real\n\n```rust\n# not a heading\n```\n\n## Also real\n";
        let items = parse_outline(md);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].title, "Real");
        assert_eq!(items[1].title, "Also real");
    }

    #[test]
    fn skips_indented_code() {
        let md = "# A\n\n    # indented code\n\n## B\n";
        let items = parse_outline(md);
        assert_eq!(items.len(), 2);
    }

    #[test]
    fn trims_closing_hashes() {
        let md = "# Title #\n";
        let items = parse_outline(md);
        assert_eq!(items[0].title, "Title");
    }

    #[test]
    fn requires_space_after_hashes() {
        let md = "#NotHeading\n# Valid\n";
        let items = parse_outline(md);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].title, "Valid");
    }

    #[test]
    fn extracts_mermaid_block() {
        let md = "# Doc\n\n```mermaid\ngraph TD\n  A-->B\n```\n\nafter\n";
        let blocks = extract_mermaid_blocks(md);
        assert_eq!(blocks.len(), 1);
        assert!(blocks[0].source.contains("graph TD"));
        assert!(blocks[0].source.contains("A-->B"));
        assert_eq!(blocks[0].start_line, 4);
    }

    #[test]
    fn no_mermaid_block() {
        let md = "```rust\nfn main(){}\n```\n";
        assert!(extract_mermaid_blocks(md).is_empty());
    }
}

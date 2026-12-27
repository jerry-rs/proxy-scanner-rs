use std::borrow::Cow;

use rust_embed::RustEmbed;

#[derive(RustEmbed)]
#[folder = "web/build"]
struct WebAssets;

const IMMUTABLE_CACHE_CONTROL: &str = "public, max-age=31536000, immutable";
pub const NO_CACHE_CONTROL: &str = "no-cache";
const DEFAULT_STATIC_CACHE_CONTROL: &str = "public, max-age=3600";

pub struct StaticAsset {
    pub bytes: Cow<'static, [u8]>,
    pub content_type: String,
    pub cache_control: &'static str,
}

/// 根据相对路径查找嵌入式前端静态资源（Release 模式零拷贝返回），并计算对应的 Content-Type 与缓存策略。
pub fn get_asset(path: &str) -> Option<StaticAsset> {
    let asset = WebAssets::get(path)?;
    let mime = mime_guess::from_path(path).first_or_octet_stream();
    let content_type = if mime.as_ref() == "text/html" {
        "text/html; charset=utf-8".to_string()
    } else {
        mime.as_ref().to_string()
    };
    let cache_control = cache_control_for(path);

    Some(StaticAsset {
        bytes: asset.data,
        content_type,
        cache_control,
    })
}

/// 获取 SPA 回退入口 `index.html` 字节内容（Release 模式零拷贝）。
pub fn get_index_html() -> Option<Cow<'static, [u8]>> {
    WebAssets::get("index.html").map(|index| index.data)
}

fn cache_control_for(path: &str) -> &'static str {
    if path.starts_with("_app/immutable/") {
        IMMUTABLE_CACHE_CONTROL
    } else if path == "index.html" {
        NO_CACHE_CONTROL
    } else {
        DEFAULT_STATIC_CACHE_CONTROL
    }
}

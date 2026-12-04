// SPDX-License-Identifier: GPL-3.0-or-later

//! yumd: a plain native Markdown viewer.
//!
//! Usage: `yumd <file.md>`
//!
//! The program renders the Markdown file to HTML and shows it in a native
//! window (WebKitGTK through `wry`). The page uses black text on a white
//! background. Relative images and links to other Markdown files work,
//! because the custom `yumd://` protocol serves files from the disk.

use std::borrow::Cow;
use std::path::{Path, PathBuf};

use pulldown_cmark::{CowStr, Event, Options, Parser, Tag, TagEnd, html};
use tao::{
    dpi::LogicalSize,
    event::{Event as TaoEvent, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    window::WindowBuilder,
};
use wry::{
    WebViewBuilder,
    http::{Request, Response, header::CONTENT_TYPE},
};

const STYLE: &str = include_str!("style.css");
const SCRIPT: &str = include_str!("keys.js");

enum UserEvent {
    Quit,
    SetTitle(String),
}

fn main() {
    let arg = match std::env::args_os().nth(1) {
        Some(a) => PathBuf::from(a),
        None => {
            eprintln!("usage: yumd <file.md>");
            std::process::exit(2);
        }
    };
    let file = match std::fs::canonicalize(&arg) {
        Ok(p) if p.is_file() => p,
        _ => {
            eprintln!("yumd: cannot open '{}'", arg.display());
            std::process::exit(1);
        }
    };

    // WebKitGTK can show an empty window on some Wayland and NVIDIA setups.
    // This setting prevents that. The user can override it.
    if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
        // SAFETY: no other threads exist yet.
        unsafe { std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1") };
    }

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let window = WindowBuilder::new()
        .with_title(title_for(&file))
        .with_inner_size(LogicalSize::new(960.0, 1000.0))
        .build(&event_loop)
        .expect("cannot create window");

    let start_url = format!("yumd://localhost{}", encode_path(&file));
    let ipc_proxy = event_loop.create_proxy();

    let builder = WebViewBuilder::new()
        .with_custom_protocol("yumd".into(), |_id, request| serve(request))
        .with_url(start_url)
        .with_background_color((255, 255, 255, 255))
        .with_navigation_handler(|url| {
            if url.starts_with("yumd://") {
                return true;
            }
            // Open web links and mail links in the default application.
            let _ = std::process::Command::new("xdg-open").arg(&url).spawn();
            false
        })
        .with_ipc_handler(move |req| {
            let body = req.body();
            let event = if body == "quit" {
                UserEvent::Quit
            } else if let Some(t) = body.strip_prefix("title:") {
                UserEvent::SetTitle(t.to_string())
            } else {
                return;
            };
            let _ = ipc_proxy.send_event(event);
        });

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let _webview = {
        use tao::platform::unix::WindowExtUnix;
        use wry::WebViewBuilderExtUnix;
        let vbox = window.default_vbox().expect("no GTK container");
        builder.build_gtk(vbox).expect("cannot create web view")
    };
    #[cfg(any(target_os = "windows", target_os = "macos"))]
    let _webview = builder.build(&window).expect("cannot create web view");

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            TaoEvent::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            }
            | TaoEvent::UserEvent(UserEvent::Quit) => *control_flow = ControlFlow::Exit,
            TaoEvent::UserEvent(UserEvent::SetTitle(t)) => window.set_title(&t),
            _ => {}
        }
    });
}

fn title_for(path: &Path) -> String {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned());
    format!("{} - yumd", name.unwrap_or_default())
}

/// Serves one request for the `yumd://` protocol.
/// The URL path is an absolute path on the disk.
fn serve(request: Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
    let path = PathBuf::from(decode_path(request.uri().path()));
    let reply = |status: u16, mime: &str, body: Vec<u8>| {
        Response::builder()
            .status(status)
            .header(CONTENT_TYPE, mime)
            .body(Cow::Owned(body))
            .unwrap()
    };

    match std::fs::read(&path) {
        Ok(bytes) if is_markdown(&path) => {
            let text = String::from_utf8_lossy(&bytes);
            let page = render_page(&text, &title_for(&path));
            reply(200, "text/html; charset=utf-8", page.into_bytes())
        }
        Ok(bytes) => reply(200, mime_for(&path), bytes),
        Err(e) => {
            let msg = format!("cannot read {}: {e}", path.display());
            reply(404, "text/plain; charset=utf-8", msg.into_bytes())
        }
    }
}

fn is_markdown(path: &Path) -> bool {
    matches!(
        ext(path).as_str(),
        "md" | "markdown" | "mdown" | "mkd" | "mkdn" | "mdwn" | "mdx"
    )
}

fn ext(path: &Path) -> String {
    path.extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

fn mime_for(path: &Path) -> &'static str {
    match ext(path).as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "bmp" => "image/bmp",
        "ico" => "image/x-icon",
        "html" | "htm" => "text/html; charset=utf-8",
        "css" => "text/css",
        "js" => "text/javascript",
        "pdf" => "application/pdf",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "txt" | "rs" | "py" | "toml" | "json" | "yaml" | "yml" | "sh" => {
            "text/plain; charset=utf-8"
        }
        _ => "application/octet-stream",
    }
}

/// Converts Markdown text to a full HTML page.
fn render_page(markdown: &str, title: &str) -> String {
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_HEADING_ATTRIBUTES
        | Options::ENABLE_GFM
        | Options::ENABLE_DEFINITION_LIST;
    let markdown = strip_front_matter(markdown);
    let events = add_heading_ids(Parser::new_ext(markdown, options).collect());

    let mut body = String::with_capacity(markdown.len() * 2);
    html::push_html(&mut body, events.into_iter());

    format!(
        "<!DOCTYPE html>\n<html><head><meta charset=\"utf-8\">\
         <meta name=\"color-scheme\" content=\"light\">\
         <title>{}</title><style>{STYLE}</style></head>\
         <body><article class=\"markdown-body\">{body}</article>\
         <script>{SCRIPT}</script></body></html>",
        escape_html(title)
    )
}

/// Removes a YAML front matter block (`---` ... `---`) at the top of the file.
fn strip_front_matter(text: &str) -> &str {
    let rest = match text.strip_prefix("---\n").or_else(|| text.strip_prefix("---\r\n")) {
        Some(r) => r,
        None => return text,
    };
    let mut offset = 0;
    for line in rest.split_inclusive('\n') {
        let trimmed = line.trim_end();
        offset += line.len();
        if trimmed == "---" || trimmed == "..." {
            return &rest[offset..];
        }
    }
    text
}

/// Gives each heading an `id` (GitHub style), so `#section` links work.
fn add_heading_ids(mut events: Vec<Event<'_>>) -> Vec<Event<'_>> {
    let mut used: Vec<String> = Vec::new();
    let mut i = 0;
    while i < events.len() {
        if let Event::Start(Tag::Heading { id: None, .. }) = &events[i] {
            let mut text = String::new();
            let mut j = i + 1;
            while j < events.len() {
                match &events[j] {
                    Event::End(TagEnd::Heading(_)) => break,
                    Event::Text(t) | Event::Code(t) => text.push_str(t),
                    _ => {}
                }
                j += 1;
            }
            let base = slugify(&text);
            let mut slug = base.clone();
            let mut n = 1;
            while used.contains(&slug) {
                slug = format!("{base}-{n}");
                n += 1;
            }
            used.push(slug.clone());
            if let Event::Start(Tag::Heading { id, .. }) = &mut events[i] {
                *id = Some(CowStr::from(slug));
            }
        } else if let Event::Start(Tag::Heading { id: Some(id), .. }) = &events[i] {
            used.push(id.to_string());
        }
        i += 1;
    }
    events
}

fn slugify(text: &str) -> String {
    text.trim()
        .to_lowercase()
        .chars()
        .filter_map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                Some(c)
            } else if c == ' ' {
                Some('-')
            } else {
                None
            }
        })
        .collect()
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Percent-encodes a path for use in a URL.
fn encode_path(path: &Path) -> String {
    let mut out = String::new();
    for b in path.to_string_lossy().bytes() {
        if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Decodes a percent-encoded URL path.
fn decode_path(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Some(v) = std::str::from_utf8(&bytes[i + 1..i + 3])
                .ok()
                .and_then(|h| u8::from_str_radix(h, 16).ok())
            {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

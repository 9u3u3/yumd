# yumd

yumd is a plain, native Markdown viewer for the desktop. It is written in Rust.

You give it one command, and it opens a Markdown file in a window:

```sh
yumd README.md
```

The page shows black text on a white background. yumd does not edit files. It only shows them.

## Features

- CommonMark and GitHub Flavored Markdown:
  - headings, bold, italic, strikethrough, inline code
  - ordered lists, bullet lists, nested lists, task lists
  - block quotes and GitHub alerts (`> [!NOTE]`, `> [!WARNING]`, and others)
  - fenced code blocks
  - tables with left, center, and right alignment
  - footnotes and definition lists
  - raw HTML, for example `<p align="center">`
- Local images load from paths relative to the Markdown file.
- Links to other `.md` files open in the same window.
- Web links open in your default browser.
- `#section` links go to the correct heading.
- yumd does not show a YAML front matter block at the top of a file.

## Keys

| Key | Action |
|---|---|
| `Ctrl+Q` or `Ctrl+W` | Close the window |
| `Ctrl+R` or `F5` | Reload the file |
| `Alt+Left` | Go back |
| `Alt+Right` | Go forward |

## Requirements

yumd uses WebKitGTK to show the page. It is tested on Linux only.

You need:

- A recent stable Rust toolchain (the code uses Rust edition 2024 and is tested with Rust 1.98)
- WebKitGTK 4.1 and GTK 3

Install the libraries with your package manager:

```sh
# Arch Linux
sudo pacman -S webkit2gtk-4.1 gtk3

# Debian and Ubuntu
sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev

# Fedora
sudo dnf install webkit2gtk4.1-devel gtk3-devel
```

## Install

```sh
git clone https://github.com/9u3u3/yumd.git
cd yumd
cargo install --path .
```

Cargo puts the `yumd` binary in `~/.cargo/bin`. Make sure that this folder is on your `PATH`.

### Open Markdown files from your file manager (optional)

```sh
cp yumd.desktop ~/.local/share/applications/
xdg-mime default yumd.desktop text/markdown
```

## How it works

1. `pulldown-cmark` converts the Markdown file to HTML.
2. A native window (`tao`) holds a WebKitGTK web view (`wry`).
3. A custom `yumd://` protocol serves the HTML page and the local files, such as images.

The code is in `src/main.rs`. The page style is in `src/style.css`.

## Troubleshooting

On some Wayland and NVIDIA systems, WebKitGTK shows an empty window. yumd sets `WEBKIT_DISABLE_DMABUF_RENDERER=1` to prevent this problem. If you set this variable yourself, yumd uses your value.

## License

yumd is free software. You can redistribute it and modify it under the terms of the GNU General Public License, version 3 or (at your option) any later version. See [LICENSE](LICENSE) for the full text.

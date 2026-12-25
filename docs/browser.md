# The browser

> `src/browser/` is the only other program on GuiOS: Servo, started once for each browser window. The
> app shows what it draws, and works without it.

```mermaid
sequenceDiagram
    participant app as App (PID 1)
    participant browser as Browser (user 1000)
    app->>browser: start, with one end of a socket
    app->>browser: Order: load, press, resize
    browser->>app: News: title, address, picture (dma-buf)
    app->>app: show the picture without copying
    app->>browser: Order::Free, two pictures later
```

- `src/browser/src/main.rs` runs Servo and follows orders (`Order`) such as "load" or "press"; it answers with `News`, such as the title. `App::update` looks for them once per frame.
- It draws into three textures of its own (`surface.rs`), with OpenGL that Zink translates to Vulkan. Their memory goes to the app as dma-buf files through the socket, and `platform/gpu/pictures.rs` shows them without copying (`Shape::Picture`). A picture is given back (`Order::Free`) when the second one after it arrives, because the graphics card may still be showing it before; that also limits pages to 60 frames per second.
- It runs as user 1000 with an empty environment, and cannot open `/data`. That is separation by user, not a sandbox: there is no seccomp, no namespace and no limit for its memory, and all browser windows are the same user.
- Never trust what comes from the browser program: a page could have taken it over. `platform/web/mod.rs` checks sizes and numbers.
- `tools/browser.sh` builds everything inside `build/browser/alpine` with `bwrap`, because Servo's C++ parts need a compiler and libraries for musl. SpiderMonkey is built from source. `src/browser/alpine` names the Alpine packages, and `src/browser/alpine.lock` has the exact versions of all that get installed; `tools/alpine.sh` makes the folder match it.
- QEMU loads `build/browser.img` as an additional initramfs, which the kernel unpacks over the embedded one. It holds `/usr/lib/browser`, fonts (Latin, Greek and Cyrillic) and the certificates for HTTPS.
- Nothing is remembered: no cookies, history or cache after closing the window. Links that want a new window open in the same one. Dialogs, lists to choose from, downloads and sound are missing.
